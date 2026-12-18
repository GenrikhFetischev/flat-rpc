//! Transport-independent unary calls over complete binary messages.
//!
//! This in-process adapter echoes the raw request body in a success frame.
//! Generated bindings handle verification of application tables.
//!
//! ```
//! use flat_rpc_client::Connection;
//! use flat_rpc_core::{Frame, Kind, DEFAULT_LIMIT};
//!
//! # tokio::runtime::Builder::new_current_thread().build().unwrap().block_on(async {
//! let (connection, mut driver) = Connection::builder().build().unwrap();
//! let echo = async {
//!     let write = driver.next().await.unwrap();
//!     let request = Frame::decode(write.bytes(), DEFAULT_LIMIT).unwrap();
//!     assert_eq!(request.kind, Kind::Request("Echo.Run"));
//!     let reply = Frame { id: request.id, kind: Kind::Success, body: request.body }
//!         .encode(DEFAULT_LIMIT).unwrap();
//!     write.sent();
//!     driver.receive(&reply).unwrap();
//! };
//! let (result, ()) = tokio::join!(connection.call("Echo.Run", &[1, 2]), echo);
//! assert_eq!(result.unwrap(), [1, 2]);
//! connection.close().await;
//! # });
//! ```
use flat_rpc_core::{Frame, Kind, DEFAULT_LIMIT};
use futures_util::future::BoxFuture;
#[cfg(feature = "tokio-util")]
use futures_util::future::{select, Either};
use futures_util::{future::Shared as SharedFuture, FutureExt};
use std::sync::atomic::{AtomicBool, Ordering};
use std::{
    collections::BTreeMap,
    sync::{Arc, Mutex},
};
use std::{
    future::{Future, IntoFuture},
    time::Duration,
};
use std::{sync::atomic::AtomicU32, task::Poll};
use tokio::sync::{oneshot, Notify};

#[derive(Debug, PartialEq, Eq, Clone)]
#[non_exhaustive]
pub enum ClientError {
    InvalidResponse,
    Timeout,
    Aborted,
    Disconnected {
        outcome_unknown: bool,
    },
    IdExhausted,
    Remote {
        code: u16,
        message: Option<String>,
        details: Option<Vec<u8>>,
        retry_after_ms: u32,
    },
    Protocol,
    InvalidRequest,
    Capacity,
    InvalidConfig,
}
impl std::fmt::Display for ClientError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        if let Self::Remote { code, .. } = self {
            write!(f, "remote RPC error {code}")
        } else {
            write!(f, "{self:?}")
        }
    }
}
impl std::error::Error for ClientError {}
pub type Reply = Result<Vec<u8>, ClientError>;
type Deadline = SharedFuture<BoxFuture<'static, ClientError>>;
struct Entry {
    deadline: Deadline,
    started: Arc<AtomicBool>,
    queued: Option<Vec<u8>>,
    reply: oneshot::Sender<Reply>,
}
#[derive(Default)]
struct State {
    closed: bool,
    preparing: usize,
    stats: Stats,
    highest: u32,
    pending: BTreeMap<u32, Entry>,
}
#[derive(Default, Copy, Clone, Debug)]
pub struct Stats {
    pub active_calls: usize,
    pub connections: usize,
    pub completed: u64,
    pub failed: u64,
    pub timed_out: u64,
    pub rejected: u64,
    pub buffered_bytes: usize,
}
struct Shared {
    config: Arc<Builder>,
    state: Mutex<State>,
    ready: Notify,
    stopped: Notify,
}
#[derive(Clone)]
pub struct Connection {
    owner: Arc<Owner>,
    shutdown: Option<SharedFuture<BoxFuture<'static, ()>>>,
}
struct Owner {
    current: Mutex<Arc<Shared>>,
    stopped: Arc<Notify>,
    closed: AtomicBool,
}
impl Owner {
    fn close(&self) {
        let current = self.current.lock().unwrap();
        self.closed.store(true, Ordering::Release);
        let shared = current.clone();
        drop(current);
        shared.stop(false);
        self.stopped.notify_waiters();
    }
}

/// A transport can replace a retired driver without retaining the caller.
pub struct Recovery(std::sync::Weak<Owner>, Arc<Notify>);
impl Recovery {
    pub async fn closed(&self) {
        let stopped = self.1.notified();
        if self
            .0
            .upgrade()
            .is_some_and(|o| !o.closed.load(Ordering::Acquire))
        {
            stopped.await;
        }
    }
    /// Install fresh connection state after the previous driver was dropped.
    pub fn restart(&self) -> Option<Driver> {
        let owner = self.0.upgrade()?;
        let mut current = owner.current.lock().unwrap();
        if owner.closed.load(Ordering::Acquire) || !current.state.lock().unwrap().closed {
            return None;
        }
        *current = Shared::new(current.config.clone());
        Some(Driver(current.clone()))
    }
}

impl Drop for Owner {
    fn drop(&mut self) {
        self.close()
    }
}
impl Drop for Driver {
    fn drop(&mut self) {
        self.0.stop(false)
    }
}
impl Shared {
    fn stop(&self, protocol: bool) {
        let mut s = self.state.lock().unwrap();
        if s.closed {
            return;
        }
        s.closed = true;
        s.stats.failed += s.preparing as u64;
        s.preparing = 0;
        let entries = std::mem::take(&mut s.pending);
        s.stats.failed += entries.len() as u64;
        for e in entries.values() {
            if let Some(b) = &e.queued {
                s.stats.buffered_bytes -= b.len()
            }
        }
        drop(s);
        self.ready.notify_one();

        for e in entries.into_values() {
            let error = if protocol {
                ClientError::Protocol
            } else {
                ClientError::Disconnected {
                    outcome_unknown: e.queued.is_none(),
                }
            };
            let _ = e.reply.send(Err(error));
        }
        self.stopped.notify_waiters();
    }
}
pub struct Driver(Arc<Shared>);
type Timer = Box<dyn Fn(Duration) -> BoxFuture<'static, ()> + Send + Sync>;
fn valid(d: Duration) -> bool {
    d >= Duration::from_millis(1)
        && d <= Duration::from_millis(i32::MAX as u64)
        && d.subsec_nanos().is_multiple_of(1_000_000)
}
type Interceptor = Box<
    dyn for<'a> Fn(&'a str, &'a [u8], BoxFuture<'a, Reply>) -> BoxFuture<'a, Reply> + Send + Sync,
>;
pub struct Builder {
    hooks: Vec<Interceptor>,
    timer: Timer,
    timeout: Duration,
    limit: u32,
    pending: usize,
    buffered: usize,
    frame: usize,
}
impl Builder {
    pub fn interceptor(
        mut self,
        f: impl for<'a> Fn(&'a str, &'a [u8], BoxFuture<'a, Reply>) -> BoxFuture<'a, Reply>
            + Send
            + Sync
            + 'static,
    ) -> Self {
        self.hooks.push(Box::new(f));
        self
    }
    pub fn timer<F: Future<Output = ()> + Send + 'static>(
        mut self,
        f: impl Fn(Duration) -> F + Send + Sync + 'static,
    ) -> Self {
        self.timer = Box::new(move |d| Box::pin(f(d)));
        self
    }
    pub fn timeout(mut self, d: Duration) -> Self {
        self.timeout = d;
        self
    }
    pub fn id_limit(mut self, n: u32) -> Self {
        self.limit = n;
        self
    }
    pub fn max_pending(mut self, n: usize) -> Self {
        self.pending = n;
        self
    }
    pub fn max_buffered_bytes(mut self, n: usize) -> Self {
        self.buffered = n;
        self
    }
    pub fn max_frame_size(mut self, n: usize) -> Self {
        self.frame = n;
        self
    }
    /// Give the adapter exclusive access to replacing a retired driver.
    pub fn build_with_recovery(self) -> Result<(Connection, Driver, Recovery), ClientError> {
        let (connection, driver) = self.build()?;
        let recovery = Recovery(
            Arc::downgrade(&connection.owner),
            connection.owner.stopped.clone(),
        );
        Ok((connection, driver, recovery))
    }
    pub fn build(self) -> Result<(Connection, Driver), ClientError> {
        if !valid(self.timeout)
            || self.limit == 0
            || self.pending == 0
            || self.buffered == 0
            || self.frame == 0
        {
            return Err(ClientError::InvalidConfig);
        }
        let shared = Shared::new(Arc::new(self));
        Ok((
            Connection {
                owner: Arc::new(Owner {
                    current: Mutex::new(shared.clone()),
                    stopped: Arc::new(Notify::new()),
                    closed: AtomicBool::new(false),
                }),
                shutdown: None,
            },
            Driver(shared),
        ))
    }
}
impl Shared {
    fn new(config: Arc<Builder>) -> Arc<Self> {
        Arc::new(Self {
            config,
            state: Mutex::default(),
            ready: Notify::new(),
            stopped: Notify::new(),
        })
    }
}
#[derive(Debug, PartialEq, Eq)]
pub enum ConnectionState {
    Connected,
    Draining,
    Closed,
}
impl State {
    fn phase(&self, limit: u32) -> ConnectionState {
        if self.closed {
            ConnectionState::Closed
        } else if self.highest < limit {
            ConnectionState::Connected
        } else if self.pending.is_empty() {
            ConnectionState::Closed
        } else {
            ConnectionState::Draining
        }
    }
}
impl Connection {
    fn current(&self) -> Arc<Shared> {
        self.owner.current.lock().unwrap().clone()
    }

    /// Attach the completion of a background transport before sharing the handle.
    /// The task must not own a connection handle.
    pub fn with_shutdown(mut self, done: impl Future<Output = ()> + Send + 'static) -> Self {
        self.shutdown = Some(done.boxed().shared());
        self
    }
    pub async fn close(&self) {
        self.owner.close();
        if let Some(done) = &self.shutdown {
            done.clone().await;
        }
    }
    pub fn state(&self) -> ConnectionState {
        let current = self.current();
        let state = current.state.lock().unwrap();
        state.phase(current.config.limit)
    }
    pub fn is_connected(&self) -> bool {
        self.state() == ConnectionState::Connected
    }
    pub fn builder() -> Builder {
        Builder {
            hooks: Vec::new(),
            timer: Box::new(|d| Box::pin(futures_timer::Delay::new(d))),
            timeout: Duration::from_secs(10),
            limit: u32::MAX,
            pending: 64,
            buffered: 4 << 20,
            frame: DEFAULT_LIMIT,
        }
    }
    pub fn stats(&self) -> Stats {
        let current = self.current();
        let s = current.state.lock().unwrap();
        Stats {
            active_calls: s.pending.len() + s.preparing,
            connections: usize::from(s.phase(current.config.limit) != ConnectionState::Closed),
            ..s.stats
        }
    }
    pub fn pending_count(&self) -> usize {
        self.stats().active_calls
    }
    pub fn call<'a>(&'a self, route: &'a str, body: &'a [u8]) -> Call<'a> {
        Call {
            #[cfg(feature = "tokio-util")]
            token: None,
            connection: std::borrow::Cow::Borrowed(self),
            route,
            body: body.into(),
            decode: Ok,
            timeout: self.current().config.timeout,
        }
    }
    /// Build a typed call from a packed request and a verified reply decoder.
    pub fn typed_call<T>(
        &self,
        route: &'static str,
        body: Vec<u8>,
        decode: fn(Vec<u8>) -> Result<T, ClientError>,
    ) -> Call<'static, T> {
        Call {
            #[cfg(feature = "tokio-util")]
            token: None,
            connection: std::borrow::Cow::Owned(self.clone()),
            route,
            body: body.into(),
            decode,
            timeout: self.current().config.timeout,
        }
    }
}
impl Shared {
    async fn send(
        &self,
        route: &str,
        body: &[u8],
        timeout: Duration,
        #[cfg(feature = "tokio-util")] token: Option<tokio_util::sync::CancellationToken>,
    ) -> Reply {
        if !valid(timeout) {
            self.state.lock().unwrap().stats.rejected += 1;
            return Err(ClientError::InvalidConfig);
        }
        #[cfg(feature = "tokio-util")]
        if token.as_ref().is_some_and(|t| t.is_cancelled()) {
            self.state.lock().unwrap().stats.rejected += 1;
            return Err(ClientError::Aborted);
        }
        let stopped = self.stopped.notified();
        {
            let mut s = self.state.lock().unwrap();
            let rejection = if s.closed {
                Some(ClientError::Disconnected {
                    outcome_unknown: false,
                })
            } else if s.highest == self.config.limit {
                Some(ClientError::IdExhausted)
            } else if s.preparing + s.pending.len() >= self.config.pending {
                Some(ClientError::Capacity)
            } else {
                None
            };
            if let Some(error) = rejection {
                s.stats.rejected += 1;
                return Err(error);
            }
            s.preparing += 1;
        }
        let started = Arc::new(AtomicBool::new(false));
        let timer = (self.config.timer)(timeout);
        let deadline = async move {
            #[cfg(feature = "tokio-util")]
            if let Some(token) = token {
                return match select(timer, Box::pin(token.cancelled())).await {
                    Either::Left(_) => ClientError::Timeout,
                    Either::Right(_) => ClientError::Aborted,
                };
            }
            timer.await;
            ClientError::Timeout
        }
        .boxed()
        .shared();
        let mut slot = Admission {
            deadline: deadline.clone(),
            started: started.clone(),
            shared: self,
            active: true,
        };
        let issued = AtomicU32::new(0);
        let mut next: BoxFuture<'_, Reply> =
            Box::pin(self.enqueue(route, body, &mut slot, &issued));
        for hook in self.config.hooks.iter().rev() {
            next = Box::pin(async move { hook(route, body, next).await });
        }
        let mut stopped = std::pin::pin!(stopped);
        let mut deadline = Box::pin(deadline);
        let result = std::future::poll_fn(|cx| {
            let closed = stopped.as_mut().poll(cx).is_ready();
            let elapsed = deadline.as_mut().poll(cx);
            if closed || elapsed.is_ready() {
                // Give an already settled wire result to middleware once. Before
                // admission or while pending, never resume a cancelled hook.
                let id = issued.load(Ordering::Relaxed);
                let mut s = self.state.lock().unwrap();
                let settled = id != 0 && !s.pending.contains_key(&id);
                let error = if closed || s.closed {
                    ClientError::Disconnected {
                        outcome_unknown: started.load(Ordering::Acquire),
                    }
                } else if let Poll::Ready(error) = elapsed {
                    if !settled && error == ClientError::Timeout {
                        s.stats.timed_out += 1;
                    }
                    error
                } else {
                    unreachable!()
                };
                let removed = if !settled && id != 0 {
                    let e = s.pending.remove(&id).unwrap();
                    if let Some(b) = &e.queued {
                        s.stats.buffered_bytes -= b.len();
                    }
                    s.stats.failed += 1;
                    Some(e)
                } else {
                    None
                };
                drop(s);
                if removed.is_some() {
                    self.ready.notify_one();
                }
                if settled {
                    if let Poll::Ready(reply) = next.as_mut().poll(cx) {
                        return Poll::Ready(reply);
                    }
                }
                return Poll::Ready(Err(error));
            }
            next.as_mut().poll(cx)
        })
        .await;
        drop(next);
        if slot.active && result.is_ok() {
            let mut s = self.state.lock().unwrap();
            if s.closed {
                return Err(ClientError::Disconnected {
                    outcome_unknown: false,
                });
            }
            {
                s.preparing -= 1;
                s.stats.completed += 1;
            }
            slot.active = false;
        }
        result
    }
    async fn enqueue(
        &self,
        route: &str,
        body: &[u8],
        slot: &mut Admission<'_>,
        issued: &AtomicU32,
    ) -> Reply {
        let (reply, rx) = oneshot::channel();
        let _guard;
        {
            let mut s = self.state.lock().unwrap();
            slot.active = false;
            if s.closed {
                s.stats.rejected += 1;
                return Err(ClientError::Disconnected {
                    outcome_unknown: false,
                });
            }
            s.preparing -= 1;
            if s.highest == self.config.limit {
                s.stats.rejected += 1;
                return Err(ClientError::IdExhausted);
            }
            let id = s.highest + 1;
            let bytes = Frame {
                id,
                kind: Kind::Request(route),
                body,
            }
            .encode(self.config.frame)
            .map_err(|_| {
                s.stats.rejected += 1;
                ClientError::InvalidRequest
            })?;
            if bytes.len() > self.config.buffered - s.stats.buffered_bytes {
                s.stats.rejected += 1;
                return Err(ClientError::Capacity);
            }
            s.stats.buffered_bytes += bytes.len();
            _guard = Guard(self, id);
            issued.store(id, Ordering::Relaxed);
            s.highest = id;
            s.pending.insert(
                id,
                Entry {
                    deadline: slot.deadline.clone(),
                    started: slot.started.clone(),
                    queued: Some(bytes),
                    reply,
                },
            );
        }
        self.ready.notify_one();
        rx.await.unwrap_or(Err(ClientError::Protocol))
    }
}
struct Admission<'a> {
    deadline: Deadline,
    started: Arc<AtomicBool>,
    shared: &'a Shared,
    active: bool,
}
impl Drop for Admission<'_> {
    fn drop(&mut self) {
        if self.active {
            let mut s = self.shared.state.lock().unwrap();
            if s.closed {
                return;
            }
            s.preparing -= 1;
            s.stats.failed += 1;
        }
    }
}
pub struct Call<'a, T = Vec<u8>> {
    decode: fn(Vec<u8>) -> Result<T, ClientError>,
    #[cfg(feature = "tokio-util")]
    token: Option<tokio_util::sync::CancellationToken>,
    connection: std::borrow::Cow<'a, Connection>,
    route: &'a str,
    body: std::borrow::Cow<'a, [u8]>,
    timeout: Duration,
}
impl<T> Call<'_, T> {
    #[cfg(feature = "tokio-util")]
    pub fn cancellation_token(mut self, t: tokio_util::sync::CancellationToken) -> Self {
        self.token = Some(t);
        self
    }
    pub fn timeout(mut self, d: Duration) -> Self {
        self.timeout = d;
        self
    }
}
impl<'a, T: 'a> IntoFuture for Call<'a, T> {
    type Output = Result<T, ClientError>;
    type IntoFuture = BoxFuture<'a, Self::Output>;
    fn into_future(self) -> Self::IntoFuture {
        Box::pin(async move {
            let reply = self
                .connection
                .current()
                .send(
                    self.route,
                    &self.body,
                    self.timeout,
                    #[cfg(feature = "tokio-util")]
                    self.token,
                )
                .await?;
            (self.decode)(reply)
        })
    }
}
struct Guard<'a>(&'a Shared, u32);
impl Drop for Guard<'_> {
    fn drop(&mut self) {
        let mut s = self.0.state.lock().unwrap();
        if let Some(e) = s.pending.remove(&self.1) {
            if let Some(b) = e.queued {
                s.stats.buffered_bytes -= b.len();
            }
            s.stats.failed += 1;

            drop(s);
            self.0.ready.notify_one();
        }
    }
}
pub struct Write(Vec<u8>, Arc<Shared>, bool);
impl Drop for Write {
    fn drop(&mut self) {
        self.1.state.lock().unwrap().stats.buffered_bytes -= self.0.len();
        if !self.2 {
            self.1.stop(false)
        }
    }
}
impl Write {
    /// Interrupt a blocked transport write when the connection shuts down.
    pub async fn closed(&self) {
        let stopped = self.1.stopped.notified();
        if !self.1.state.lock().unwrap().closed {
            stopped.await;
        }
    }

    pub fn bytes(&self) -> &[u8] {
        &self.0
    }
    pub fn sent(mut self) {
        self.2 = true
    }
}
/// Outbound stream borrowed from a duplex driver.
pub struct Outbound<'a>(&'a Driver);
impl Outbound<'_> {
    pub async fn next(&mut self) -> Option<Write> {
        self.0.take_next().await
    }
}
/// Inbound sink borrowed from a duplex driver.
pub struct Inbound<'a>(&'a Driver);
impl Inbound<'_> {
    pub fn receive(&mut self, bytes: &[u8]) -> Result<(), ClientError> {
        self.0.accept(bytes)
    }
}
impl Driver {
    /// Complete message limit for the transport adapter.
    pub fn max_frame_size(&self) -> usize {
        self.0.config.frame
    }

    /// Borrow the two directions separately for duplex adapters.
    pub fn split(&mut self) -> (Outbound<'_>, Inbound<'_>) {
        (Outbound(self), Inbound(self))
    }
    pub async fn next(&mut self) -> Option<Write> {
        self.take_next().await
    }
    async fn take_next(&self) -> Option<Write> {
        loop {
            let candidate = {
                let s = self.0.state.lock().unwrap();
                if s.phase(self.0.config.limit) == ConnectionState::Closed {
                    return None;
                }
                s.pending
                    .iter()
                    .find(|(_, e)| e.queued.is_some())
                    .map(|(&id, e)| (id, e.deadline.clone()))
            };
            if let Some((id, deadline)) = candidate {
                // Poll user-supplied clocks outside the connection lock. The shared
                // future keeps the caller's waker registered across driver probes.
                if let Some(error) = deadline.now_or_never() {
                    self.expire(id, error);
                    continue;
                }
                let mut s = self.0.state.lock().unwrap();
                if let Some(e) = s.pending.get_mut(&id) {
                    e.started.store(true, Ordering::Release);
                    return Some(Write(e.queued.take().unwrap(), self.0.clone(), false));
                }
                continue;
            }
            self.0.ready.notified().await;
        }
    }
    fn expire(&self, id: u32, error: ClientError) {
        let mut s = self.0.state.lock().unwrap();
        if let Some(e) = s.pending.remove(&id) {
            if let Some(bytes) = e.queued {
                s.stats.buffered_bytes -= bytes.len();
            }
            s.stats.failed += 1;
            s.stats.timed_out += u64::from(error == ClientError::Timeout);
            drop(s);
            let _ = e.reply.send(Err(error));
        }
    }
    pub fn receive(&mut self, bytes: &[u8]) -> Result<(), ClientError> {
        self.accept(bytes)
    }
    fn accept(&self, bytes: &[u8]) -> Result<(), ClientError> {
        let result = self.decode(bytes);
        if result.is_err() {
            self.0.stop(true)
        }
        result
    }
    fn decode(&self, bytes: &[u8]) -> Result<(), ClientError> {
        let f = Frame::decode(bytes, self.0.config.frame).map_err(|_| ClientError::Protocol)?;
        let deadline = self
            .0
            .state
            .lock()
            .unwrap()
            .pending
            .get(&f.id)
            .map(|e| e.deadline.clone());
        if let Some(error) = deadline.and_then(FutureExt::now_or_never) {
            self.expire(f.id, error);
        }
        let mut s = self.0.state.lock().unwrap();
        if f.id > s.highest || s.pending.get(&f.id).is_some_and(|e| e.queued.is_some()) {
            return Err(ClientError::Protocol);
        }
        let result = match f.kind {
            Kind::Request(_) => return Err(ClientError::Protocol),
            Kind::Success => Ok(f.body.to_vec()),
            Kind::Error => {
                let e =
                    flat_rpc_core::root_as_rpc_error(f.body).map_err(|_| ClientError::Protocol)?;
                Err(ClientError::Remote {
                    code: e.code(),
                    message: e.message().map(str::to_owned),
                    details: e.details().map(|d| d.bytes().to_vec()),
                    retry_after_ms: e.retry_after_ms(),
                })
            }
        };
        let entry = s.pending.remove(&f.id);
        if let Some(e) = entry {
            if result.is_ok() {
                s.stats.completed += 1
            } else {
                s.stats.failed += 1
            }
            drop(s);
            let _ = e.reply.send(result);
        }
        Ok(())
    }
}

/// Classification of a raw v1 ClientError::Remote code.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
#[non_exhaustive]
pub enum RemoteCode {
    Unspecified,
    UnknownMethod,
    InvalidRequest,
    Overloaded,
    Internal,
    RemoteUnknown(u16),
    Application(u16),
}
impl From<u16> for RemoteCode {
    fn from(code: u16) -> Self {
        match code {
            0 => Self::Unspecified,
            1 => Self::UnknownMethod,
            2 => Self::InvalidRequest,
            4 => Self::Overloaded,
            5 => Self::Internal,
            1000.. => Self::Application(code),
            _ => Self::RemoteUnknown(code),
        }
    }
}
