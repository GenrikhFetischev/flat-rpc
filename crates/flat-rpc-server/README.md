# Per-connection Rust dispatch

Call `serve` once per open connection on a current-thread Tokio runtime with time enabled. The [Notes integration tests](../../examples/notes/tests/dispatch.rs) demonstrate how to adapt a generated dispatcher. Run them with `sh examples/notes/check.sh` from the repository root.

```rust
serve(
    Limits::default(),
    async || inbound.recv().await,
    async |frame| outbound.send(frame).await.is_ok(),
    async |route, body| dispatch_notes(&store, route, body).await.map_err(map_error),
).await
```

The reader supplies complete frames and signals disconnect with None. Limit input size at the transport as well. The dispatcher verifies application payloads before invoking handlers. Only send application messages that callers may see. The writer returns true once it accepts a complete frame. Bound any additional buffering inside the transport separately.

One stalled write still counts toward the byte budget. Handler saturation returns Overloaded before invoking application code. If a completed result exceeds available space the server attempts a generic Internal reply because application effects may already have occurred. If the error cannot fit, the connection closes.

Handlers run cooperatively. Move blocking work off the executor. Timeouts drop pending futures and cannot undo completed effects. Panic isolation requires unwinding and does not suppress the host panic hook. Disconnect drops outstanding handlers and queued replies. No detached tasks are spawned.
