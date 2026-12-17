//! Binary WebSocket transport for one flat-rpc connection.
use flat_rpc_server::{serve_context, CallContext, Closed, Extensions, Failure, Limits, Server};
use futures_util::{SinkExt, StreamExt};
use tokio::io::{AsyncRead, AsyncWrite};
pub use tokio_tungstenite::tungstenite::handshake::server::{ErrorResponse, Request, Response};
use tokio_tungstenite::{
    accept_hdr_async_with_config,
    tungstenite::{handshake::server::Callback, protocol::WebSocketConfig, Message},
};

/// The host supplies the handshake policy, including origin and authentication checks.
pub async fn accept(
    stream: impl AsyncRead + AsyncWrite + Unpin,
    policy: impl Callback + Unpin,
    limits: Limits,
    dispatch: impl AsyncFn(&str, &[u8]) -> Result<Vec<u8>, Failure>,
) -> Result<(), Closed> {
    accept_context(
        stream,
        policy,
        limits,
        Extensions::default(),
        async |ctx, data| dispatch(ctx.route(), data).await,
    )
    .await
}

/// Serve registered services with host-provided metadata for this connection.
pub async fn accept_server(
    stream: impl AsyncRead + AsyncWrite + Unpin,
    policy: impl Callback + Unpin,
    server: &Server<'_>,
    connection: Extensions,
) -> Result<(), Closed> {
    accept_context(
        stream,
        policy,
        server.limits(),
        connection,
        async |ctx, data| server.router().dispatch(ctx, data).await,
    )
    .await
}

async fn accept_context(
    stream: impl AsyncRead + AsyncWrite + Unpin,
    policy: impl Callback + Unpin,
    limits: Limits,
    connection: Extensions,
    dispatch: impl AsyncFn(CallContext, &[u8]) -> Result<Vec<u8>, Failure>,
) -> Result<(), Closed> {
    let config = WebSocketConfig::default()
        .max_frame_size(Some(limits.max_frame_bytes))
        .max_message_size(Some(limits.max_frame_bytes));
    let socket = accept_hdr_async_with_config(stream, policy, Some(config))
        .await
        .map_err(|_| Closed::Protocol)?;
    let (mut writer, mut reader) = socket.split();
    serve_context(
        limits,
        connection,
        async || loop {
            match reader.next().await? {
                Ok(Message::Binary(data)) => return Some(data.to_vec()),
                Ok(Message::Ping(_) | Message::Pong(_)) => continue,
                Ok(Message::Close(_)) => return None,
                _ => return Some(Vec::new()),
            }
        },
        async |bytes| writer.send(Message::Binary(bytes.into())).await.is_ok(),
        dispatch,
    )
    .await
}
