use flat_rpc_client::Connection;
use futures_util::{SinkExt, StreamExt};
use std::time::Duration;
use tokio_tungstenite::tungstenite::{
    client::IntoClientRequest,
    http::{HeaderMap, HeaderName, HeaderValue},
};
use tokio_tungstenite::{
    tungstenite::{protocol::WebSocketConfig, Message},
    WebSocketStream,
};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Lifecycle {
    Connecting(u32),
    Backoff {
        attempt: u32,
        delay: Duration,
        reason: Loss,
    },
    Open,
    Closing,
    Closed(Loss),
}
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Loss {
    Local,
    Heartbeat,
    Peer,
    Transport,
    Protocol,
    Handshake,
}

/// Connect over ws or wss on Tokio. Use wss for credentials.
///
#[derive(Default)]
pub struct Client {
    authorization: Option<Box<dyn FnMut() -> Result<String, ConnectError> + Send>>,
    heartbeat: Option<Duration>,
    retries: u32,
    observer: Option<Box<dyn Fn(Lifecycle) + Send + Sync>>,
    headers: HeaderMap,
    caller: Option<flat_rpc_client::Builder>,
    roots: Option<rustls::RootCertStore>,
}

#[derive(Debug)]
pub struct ConnectError;

impl std::fmt::Display for ConnectError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("WebSocket configuration or connection failed")
    }
}
impl std::error::Error for ConnectError {}

impl Client {
    /// Maximum consecutive connection retries after losing an established socket.
    pub fn reconnect(mut self, attempts: u32) -> Self {
        self.retries = attempts;
        self
    }
    /// Obtain the complete Authorization header before each handshake. Use wss.
    pub fn authorization(
        mut self,
        provider: impl FnMut() -> Result<String, ConnectError> + Send + 'static,
    ) -> Self {
        self.authorization = Some(Box::new(provider));
        self
    }
    /// Ping at this interval and disconnect if the matching Pong misses the next tick.
    pub fn heartbeat(mut self, period: Duration) -> Result<Self, ConnectError> {
        if period < Duration::from_millis(1) || period > Duration::from_millis(i32::MAX as u64) {
            return Err(ConnectError);
        }
        self.heartbeat = Some(period);
        Ok(self)
    }
    pub fn observe(mut self, callback: impl Fn(Lifecycle) + Send + Sync + 'static) -> Self {
        self.observer = Some(Box::new(callback));
        self
    }
    pub fn new() -> Self {
        Self::default()
    }
    /// Configure caller limits, deadlines and interceptors before connecting.
    pub fn caller(mut self, builder: flat_rpc_client::Builder) -> Self {
        self.caller = Some(builder);
        self
    }

    /// Add an application header without overriding WebSocket negotiation.
    pub fn header(mut self, name: &str, value: &str) -> Result<Self, ConnectError> {
        let name = HeaderName::from_bytes(name.as_bytes()).map_err(|_| ConnectError)?;
        if name.as_str().starts_with("sec-websocket-")
            || matches!(
                name.as_str(),
                "host"
                    | "upgrade"
                    | "connection"
                    | "content-length"
                    | "transfer-encoding"
                    | "te"
                    | "trailer"
                    | "proxy-connection"
                    | "keep-alive"
                    | "expect"
            )
        {
            return Err(ConnectError);
        }
        let mut value = HeaderValue::from_str(value).map_err(|_| ConnectError)?;
        value.set_sensitive(true);
        self.headers.insert(name, value);
        Ok(self)
    }
    /// Trust a DER certificate in addition to the public WebPKI roots.
    pub fn add_root(mut self, der: &[u8]) -> Result<Self, ConnectError> {
        self.roots
            .get_or_insert_with(rustls::RootCertStore::empty)
            .add(der.into())
            .map_err(|_| ConnectError)?;
        Ok(self)
    }

    /// Start one background task on the current Tokio runtime.
    pub async fn connect(self, url: &str) -> Result<Connection, ConnectError> {
        let (handle, driver) = self.connect_with_driver(url).await?;
        let task = tokio::spawn(driver);
        Ok(handle.with_shutdown(async move {
            let _ = task.await;
        }))
    }
    /// Poll the returned future alongside calls. Dropping it disconnects all handles.
    pub async fn connect_with_driver(
        self,
        url: &str,
    ) -> Result<
        (
            Connection,
            impl std::future::Future<Output = ()> + Send + 'static,
        ),
        ConnectError,
    > {
        let (handle, driver, recovery) = self
            .caller
            .unwrap_or_else(Connection::builder)
            .build_with_recovery()
            .map_err(|_| ConnectError)?;
        let mut roots = self.roots.unwrap_or_else(rustls::RootCertStore::empty);
        roots.extend(webpki_roots::TLS_SERVER_ROOTS.iter().cloned());
        let tls = rustls::ClientConfig::builder_with_provider(
            rustls::crypto::aws_lc_rs::default_provider().into(),
        )
        .with_safe_default_protocol_versions()
        .map_err(|_| ConnectError)?
        .with_root_certificates(roots)
        .with_no_client_auth();
        let tls = std::sync::Arc::new(tls);
        let url = url.to_owned();
        let headers = self.headers;
        let mut provider = self.authorization;
        let mut dial = move || {
            let tls = tls.clone();
            let url = url.clone();
            let mut headers = headers.clone();
            let auth = provider.as_mut().map(|f| f());
            async move {
                if let Some(value) = auth {
                    let mut header = HeaderValue::from_str(&value?).map_err(|_| ConnectError)?;
                    header.set_sensitive(true);
                    headers.insert(hyper::header::AUTHORIZATION, header);
                }
                open(&url, headers, tls).await
            }
        };
        let notify = move |event| {
            if let Some(callback) = &self.observer {
                let _ = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| callback(event)));
            }
        };
        notify(Lifecycle::Connecting(0));
        let mut stream = dial()
            .await
            .inspect_err(|_| notify(Lifecycle::Closed(Loss::Handshake)))?;
        notify(Lifecycle::Open);
        // The driver must retire calls before the final observation, even if never polled.
        let session = (
            driver,
            LifecycleGuard {
                notify,
                reason: Loss::Local,
            },
        );
        let task = async move {
            let (mut driver, mut guard) = session;
            let notify = &guard.notify;
            let reason = 'session: loop {
                let mut reason = drive(stream, driver, self.heartbeat, &recovery).await;
                if matches!(reason, Loss::Local | Loss::Protocol) {
                    break reason;
                }
                for attempt in 1..=self.retries {
                    let delay = backoff(attempt);
                    notify(Lifecycle::Backoff {
                        attempt,
                        delay,
                        reason,
                    });
                    let retry = async {
                        tokio::time::sleep(delay).await;
                        notify(Lifecycle::Connecting(attempt));
                        tokio::time::timeout(Duration::from_secs(10), dial())
                            .await
                            .unwrap_or(Err(ConnectError))
                    };
                    let result = tokio::select! {
                        biased;
                        _ = recovery.closed() => break 'session Loss::Local,
                        result = retry => result,
                    };
                    match result {
                        Ok(next) => {
                            let Some(new_driver) = recovery.restart() else {
                                break 'session Loss::Local;
                            };
                            driver = new_driver;
                            stream = next;
                            notify(Lifecycle::Open);
                            continue 'session;
                        }
                        Err(_) => reason = Loss::Handshake,
                    }
                }
                break reason;
            };
            guard.reason = reason;
        };
        Ok((handle, task))
    }
}

struct LifecycleGuard<F: Fn(Lifecycle)> {
    notify: F,
    reason: Loss,
}
impl<F: Fn(Lifecycle)> Drop for LifecycleGuard<F> {
    fn drop(&mut self) {
        (self.notify)(Lifecycle::Closing);
        (self.notify)(Lifecycle::Closed(self.reason));
    }
}

fn backoff(attempt: u32) -> Duration {
    use std::hash::BuildHasher;
    let ceiling = (250u64 << (attempt - 1).min(7)).min(30000);
    let sample = std::collections::hash_map::RandomState::new().hash_one(attempt);
    Duration::from_millis(ceiling / 2 + sample % (ceiling / 2 + 1))
}

type Stream = hyper_util::rt::TokioIo<hyper::upgrade::Upgraded>;
async fn open(
    url: &str,
    headers: HeaderMap,
    tls: std::sync::Arc<rustls::ClientConfig>,
) -> Result<Stream, ConnectError> {
    let mut request = url.into_client_request().map_err(|_| ConnectError)?;
    if !matches!(request.uri().scheme_str(), Some("ws" | "wss"))
        || request
            .uri()
            .authority()
            .is_some_and(|a| a.as_str().contains('@'))
    {
        return Err(ConnectError);
    }
    request.headers_mut().extend(headers);
    let uri = request.uri();
    let host = uri.host().ok_or(ConnectError)?.trim_matches(['[', ']']);
    let secure = uri.scheme_str() == Some("wss");
    let port = uri.port_u16().unwrap_or(if secure { 443 } else { 80 });
    let tcp = tokio::net::TcpStream::connect((host, port))
        .await
        .map_err(|_| ConnectError)?;
    let stream = if secure {
        let name =
            rustls::pki_types::ServerName::try_from(host.to_owned()).map_err(|_| ConnectError)?;
        let tls = tokio_rustls::TlsConnector::from(tls)
            .connect(name, tcp)
            .await
            .map_err(|_| ConnectError)?;
        upgrade(request, tls).await?
    } else {
        upgrade(request, tcp).await?
    };
    Ok(stream)
}
async fn drive(
    stream: Stream,
    mut driver: flat_rpc_client::Driver,
    heartbeat: Option<Duration>,
    recovery: &flat_rpc_client::Recovery,
) -> Loss {
    let config = WebSocketConfig::default()
        .max_message_size(Some(driver.max_frame_size()))
        .max_frame_size(Some(driver.max_frame_size()));
    let socket = WebSocketStream::from_raw_socket(
        stream,
        tokio_tungstenite::tungstenite::protocol::Role::Client,
        Some(config),
    )
    .await;

    let (mut writer, mut reader) = socket.split();
    let (mut outbound, mut inbound) = driver.split();
    use std::sync::atomic::{AtomicU32, Ordering};
    let pending = AtomicU32::new(0);
    let (ping, mut pings) = tokio::sync::mpsc::channel(1);
    let watchdog = async {
        let Some(period) = heartbeat else {
            return std::future::pending().await;
        };
        for n in (1..=u32::MAX).cycle() {
            tokio::time::sleep(period).await;
            if pending.swap(n, Ordering::Relaxed) != 0 || ping.try_send(n).is_err() {
                return Loss::Heartbeat;
            }
        }
        unreachable!()
    };
    let read = async {
        use tokio_tungstenite::tungstenite::{error::ProtocolError, Error};
        while let Some(result) = reader.next().await {
            let message = match result {
                Ok(message) => message,
                Err(Error::Protocol(ProtocolError::ResetWithoutClosingHandshake)) => {
                    return Loss::Transport
                }
                Err(Error::Protocol(_) | Error::Capacity(_) | Error::Utf8(_)) => {
                    return Loss::Protocol
                }
                Err(_) => return Loss::Transport,
            };
            match message {
                Message::Binary(bytes) => {
                    if inbound.receive(&bytes).is_err() {
                        return Loss::Protocol;
                    }
                }
                Message::Ping(_) => continue,
                Message::Pong(data) => {
                    if let Ok(bytes) = data.as_ref().try_into() {
                        let _ = pending.compare_exchange(
                            u32::from_be_bytes(bytes),
                            0,
                            Ordering::Relaxed,
                            Ordering::Relaxed,
                        );
                    }
                }
                Message::Close(_) => return Loss::Peer,
                _ => return Loss::Protocol,
            }
        }
        Loss::Transport
    };
    let write = async {
        loop {
            let frame = tokio::select! {
                frame = outbound.next() => match frame {
                    Some(frame) => frame,
                    None => return Loss::Local,
                },
                Some(n) = pings.recv(), if heartbeat.is_some() => {
                    let message = Message::Ping(n.to_be_bytes().to_vec().into());
                    if writer.send(message).await.is_err() { return Loss::Transport; }
                    continue;
                }
            };
            let message = Message::Binary(frame.bytes().to_vec().into());
            tokio::select! {
                biased;
                _ = frame.closed() => return Loss::Local,
                result = writer.send(message) => if result.is_err() { return Loss::Transport; }
            }
            frame.sent();
        }
    };
    let reason = tokio::select! {
        _ = recovery.closed() => Loss::Local,
        loss = watchdog => loss,
        loss = read => loss,
        loss = write => loss,
    };
    drop(driver);
    let _ = tokio::time::timeout(Duration::from_secs(1), writer.close()).await;
    reason
}

// Tungstenite 0.30 traces the raw HTTP request, including credentials. Keep
// its framing implementation but let Hyper perform the bounded HTTP upgrade.
async fn upgrade(
    mut request: hyper::Request<()>,
    stream: impl tokio::io::AsyncRead + tokio::io::AsyncWrite + Send + Unpin + 'static,
) -> Result<hyper_util::rt::TokioIo<hyper::upgrade::Upgraded>, ConnectError> {
    use hyper::header::*;
    use hyper_util::rt::TokioIo;
    let expected = tokio_tungstenite::tungstenite::handshake::derive_accept_key(
        request.headers()[SEC_WEBSOCKET_KEY].as_bytes(),
    );
    *request.uri_mut() = request
        .uri()
        .path_and_query()
        .cloned()
        .ok_or(ConnectError)?
        .into();
    let (mut sender, connection) = hyper::client::conn::http1::handshake(TokioIo::new(stream))
        .await
        .map_err(|_| ConnectError)?;
    let response = async move {
        let response = sender
            .send_request(request.map(|_| http_body_util::Empty::<hyper::body::Bytes>::new()))
            .await
            .map_err(|_| ConnectError)?;
        let headers = response.headers();
        if response.status() != hyper::StatusCode::SWITCHING_PROTOCOLS
            || response.version() != hyper::Version::HTTP_11
            || headers.get_all(SEC_WEBSOCKET_ACCEPT).iter().count() != 1
            || headers
                .get(SEC_WEBSOCKET_ACCEPT)
                .is_none_or(|v| v != expected.as_str())
            || headers.get_all(UPGRADE).iter().count() != 1
            || headers
                .get(UPGRADE)
                .is_none_or(|v| !v.as_bytes().eq_ignore_ascii_case(b"websocket"))
            || !headers
                .get_all(CONNECTION)
                .iter()
                .filter_map(|v| v.to_str().ok())
                .flat_map(|v| v.split(','))
                .any(|v| v.trim().eq_ignore_ascii_case("upgrade"))
            || headers.contains_key(SEC_WEBSOCKET_PROTOCOL)
            || headers.contains_key(SEC_WEBSOCKET_EXTENSIONS)
        {
            return Err(ConnectError);
        }
        hyper::upgrade::on(response)
            .await
            .map(TokioIo::new)
            .map_err(|_| ConnectError)
    };
    let (_, stream) = tokio::try_join!(
        async { connection.with_upgrades().await.map_err(|_| ConnectError) },
        response
    )?;
    Ok(stream)
}
