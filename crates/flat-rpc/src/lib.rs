//! Unary RPC server and wire primitives. Enable `websocket` for the transport.
pub use flat_rpc_core as wire;
pub use flat_rpc_server::*;
#[cfg(feature = "websocket")]
pub use flat_rpc_websocket as websocket;
