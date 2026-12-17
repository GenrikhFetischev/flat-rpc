//! Transport-independent unary server. Run one serve future per connection.
mod observation;
mod router;
pub mod verify;
use flat_rpc_core::{encode_error, Frame, Kind, DEFAULT_LIMIT};
use futures_util::{
    stream::{self, FuturesUnordered},
    FutureExt, StreamExt,
};
pub use router::*;
use std::{cell::Cell, panic::AssertUnwindSafe, time::Duration};

#[derive(Clone, Copy)]
pub struct Limits {
    pub max_handlers: usize,
    pub max_frame_bytes: usize,
    pub max_queued_bytes: usize,
    pub timeout: Duration,
}

impl Default for Limits {
    fn default() -> Self {
        Self {
            max_handlers: 64,
            max_queued_bytes: 4 << 20,
            max_frame_bytes: DEFAULT_LIMIT,
            timeout: Duration::from_secs(30),
        }
    }
}

#[derive(Debug)]
pub enum Closed {
    Protocol,
    Writer,
    Backpressure,
}

#[derive(Debug)]
pub enum Failure {
    InvalidRequest,
    UnknownMethod,
    Application(u16, String),
    Internal,
}

fn reply(
    id: u32,
    result: Result<Vec<u8>, Failure>,
    limit: usize,
) -> Result<(Vec<u8>, bool), Closed> {
    let success = result.is_ok();
    let encoded = match result {
        Ok(body) => Frame {
            id,
            kind: Kind::Success,
            body: &body,
        }
        .encode(limit),
        Err(Failure::InvalidRequest) => encode_error(id, 2, "invalid request", limit),
        Err(Failure::UnknownMethod) => encode_error(id, 1, "unknown method", limit),
        Err(Failure::Application(code @ 1000.., message)) => {
            encode_error(id, code, &message, limit)
        }
        Err(_) => {
            return encode_error(id, 5, "internal error", limit)
                .map(|bytes| (bytes, false))
                .map_err(|_| Closed::Writer)
        }
    };
    encoded
        .map(|bytes| (bytes, success))
        .or_else(|_| encode_error(id, 5, "internal error", limit).map(|bytes| (bytes, false)))
        .map_err(|_| Closed::Writer)
}

/// Read one complete frame at a time until EOF (None). A false write result
/// signals transport failure. Dropping this future cancels all in-flight work.
/// Dispatch must verify application tables before invoking typed handlers.
pub async fn serve(
    limits: Limits,
    read: impl AsyncFnMut() -> Option<Vec<u8>>,
    write: impl AsyncFnMut(Vec<u8>) -> bool,
    dispatch: impl AsyncFn(&str, &[u8]) -> Result<Vec<u8>, Failure>,
) -> Result<(), Closed> {
    serve_context(
        limits,
        Extensions::default(),
        read,
        write,
        async |ctx, data| dispatch(ctx.route(), data).await,
    )
    .await
}

/// Run a context-aware dispatcher with the same limits as `serve`.
pub async fn serve_context(
    limits: Limits,
    connection: Extensions,
    read: impl AsyncFnMut() -> Option<Vec<u8>>,
    mut write: impl AsyncFnMut(Vec<u8>) -> bool,
    dispatch: impl AsyncFn(CallContext, &[u8]) -> Result<Vec<u8>, Failure>,
) -> Result<(), Closed> {
    let connection = std::rc::Rc::new(connection);
    // Eight bytes is the minimum wire size. The byte budget also covers the
    // frame currently held by write(), until the transport accepts it.
    let capacity = (limits.max_queued_bytes / 8).clamp(1, tokio::sync::Semaphore::MAX_PERMITS);
    let (out, mut queue) = tokio::sync::mpsc::channel::<Vec<u8>>(capacity);
    let available = Cell::new(limits.max_queued_bytes);
    let enqueue = |bytes: Vec<u8>| {
        let remaining = available
            .get()
            .checked_sub(bytes.len())
            .ok_or(Closed::Backpressure)?;
        out.try_send(bytes).map_err(|_| Closed::Backpressure)?;
        available.set(remaining);
        Ok::<_, Closed>(())
    };
    let writer = async {
        while let Some(bytes) = queue.recv().await {
            let size = bytes.len();
            if !write(bytes).await {
                break;
            }
            available.set(available.get() + size);
        }
        Err(Closed::Writer)
    };
    tokio::pin!(writer);
    let dispatch = &dispatch;
    let incoming = stream::unfold(read, |mut read| async move {
        read().await.map(|frame| (frame, read))
    });
    tokio::pin!(incoming);
    let mut highest = 0;
    let mut tasks = FuturesUnordered::new();
    loop {
        tokio::select! {
            result = &mut writer => return result,
            message = incoming.next() => {
                let Some(bytes) = message else { return Ok(()) };
                let request = Frame::decode(&bytes, limits.max_frame_bytes).map_err(|_| Closed::Protocol)?;
                let Kind::Request(route) = request.kind else { return Err(Closed::Protocol); };
                let id = request.id;
                if id <= highest { return Err(Closed::Protocol); }
                highest = id;
                let observation = observation::Observation::start(id);
                if tasks.len() >= limits.max_handlers {
                    let error = encode_error(id, 4, "overloaded", limits.max_frame_bytes).map_err(|_| Closed::Writer)?;
                    enqueue(error)?;
                    continue;
                }
                let start = bytes.len() - request.body.len();
                let route = route.to_owned();
                let deadline = tokio::time::Instant::now() + limits.timeout;
                let ctx = CallContext::new(id, route, connection.clone(), deadline.into_std());
                tasks.push(async move {
                    let work = ctx.cancellation().track(async { dispatch(ctx, &bytes[start..]).await });
                    let call = AssertUnwindSafe(work).catch_unwind();
                    let result = match tokio::time::timeout_at(deadline, call).await {
                        Ok(Ok(response)) => response,
                        _ => Err(Failure::Internal),
                    };
                    (id, result, observation)
                });
            }
            Some((id, result, mut observation)) = tasks.next(), if !tasks.is_empty() => {
                let (bytes, success) = reply(id, result, limits.max_frame_bytes)?;
                if bytes.len() > available.get() {
                    // The operation may already have executed. Do not report a
                    // pre-dispatch overload when its result cannot be delivered.
                    enqueue(reply(id, Err(Failure::Internal), limits.max_frame_bytes)?.0)?;
                } else {
                    enqueue(bytes)?;
                    observation.queued(success);
                }
            }
        }
    }
}
