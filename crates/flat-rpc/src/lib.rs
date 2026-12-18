//! Unary RPC server and wire primitives. Enable `websocket` for the transport.
#[cfg(feature = "client")]
pub use flat_rpc_client::{self as client, ClientError, Connection};
pub use flat_rpc_core as wire;
#[cfg(feature = "server")]
pub use flat_rpc_server::*;
#[cfg(feature = "websocket")]
#[cfg_attr(
    feature = "client",
    doc = r#"
With the facade's `client` and `websocket` features enabled,
run against a local WebSocket server on port 8080.

```no_run
# #[tokio::main(flavor = "current_thread")]
# async fn main() -> Result<(), flat_rpc::websocket::ConnectError> {
let handle = flat_rpc::websocket::Client::new()
    .header("X-Client", "notes")?
    .connect("ws://127.0.0.1:8080/").await?;
handle.close().await;
# Ok(())
# }
```
"#
)]
pub use flat_rpc_websocket as websocket;

/// Drive both halves of a framed connection alongside the caller's future.
#[cfg(feature = "in-memory")]
pub mod in_memory {
    use super::*;
    pub async fn serve(mut driver: client::Driver, server: &Server<'_>) -> Result<(), Closed> {
        let (mut outbound, mut inbound) = driver.split();
        server
            .serve(
                Extensions::default(),
                async || {
                    let write = outbound.next().await?;
                    let frame = write.bytes().to_vec();
                    write.sent();
                    Some(frame)
                },
                async |frame| inbound.receive(&frame).is_ok(),
            )
            .await
    }
}
