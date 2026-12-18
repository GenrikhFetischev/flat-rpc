//! Binary WebSocket transport for flat-rpc.
#[cfg(feature = "server")]
mod server;
#[cfg(feature = "server")]
pub use server::*;
#[cfg(feature = "client")]
mod client;
#[cfg(feature = "client")]
pub use client::*;
