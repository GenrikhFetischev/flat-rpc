# Per-connection Rust dispatch

Generated service constructors borrow a handler. Register each qualified service once and keep its handler alive while serving. Use a current-thread Tokio runtime with time enabled. Run the [bounded dispatch tests](../../examples/notes/tests/dispatch.rs) and [identity and deadline examples](../../examples/notes/tests/context.rs) with `sh examples/notes/check.sh`.

```rust
let server = Server::builder()
    .limits(Limits::default())
    .service(rpc::notes_service(&store))
    .layer(|ctx| {
        let user = ctx.connection().get::<AuthenticatedUser>()
            .ok_or_else(|| Failure::Application(1001, "denied".into()))?;
        let identity = Identity(user.id.clone());
        ctx.extensions_mut().insert(identity);
        Ok(())
    })
    .build()?;

let mut peer = Extensions::default();
peer.insert(authenticated_user);
server.serve(peer, async || inbound.recv().await,
    async |frame| outbound.send(frame).await.is_ok()).await
```

The host authenticates the peer. Connection metadata is shared read-only within that session. Each call starts with empty extensions. Use distinct Rust types for different values. Inserting a value replaces the previous value of that type. Synchronous layers run in registration order before route selection and payload validation. Returning a failure skips all remaining layers and handlers. Keep these checks short and perform asynchronous authentication in the host.

Generated handlers receive `&CallContext` before their typed request. Read `ctx.id()`, `ctx.route()`, `ctx.deadline()` and `ctx.extensions().get::<Identity>()` inside a handler. Retain `ctx.cancellation()` to observe a dropped responder future, including timeout or disconnect. A normal result or application failure leaves the flag clear. A caller abort is invisible on the wire.

For WebSockets use [accept_server](../../examples/notes/examples/websocket.rs). An existing host can call `server.router().dispatch(ctx, body).await` directly, as in the [process adapter](../../examples/notes/src/main.rs). The standalone host supplies the context, enforces deadlines, handles panics, and owns admission, frame checks and writes. The bounded server handles those duties for framed connections. The original `serve` function remains available for raw route and body callbacks.

The reader supplies complete frames and signals disconnect with None. Limit input size at the transport as well. The dispatcher verifies application payloads before invoking handlers. Only send application messages that callers may see. The writer returns true once it accepts a complete frame. Bound any additional buffering inside the transport separately.

One stalled write still counts toward the byte budget. Handler saturation returns Overloaded before invoking application code. If a completed result exceeds available space the server attempts a generic Internal reply because application effects may already have occurred. If the error cannot fit, the connection closes.

Handlers run cooperatively. Move blocking work off the executor. Timeouts drop pending futures and cannot undo completed effects. Panic isolation requires unwinding and does not suppress the host panic hook. Disconnect drops outstanding handlers and queued replies. No detached tasks are spawned.

## Tower feasibility

A future adapter can implement [Tower Service](https://docs.rs/tower-service/0.3.3/tower_service/trait.Service.html) for an owned request containing the context and body. Move a shared router handle and owned request into the returned future so it can run after the mutable service borrow ends. Keep the adapter local to the executor while handlers and extensions can use Rc. Middleware requiring Send futures needs a separate thread-safe contract.

[Tower Layer](https://docs.rs/tower-layer/latest/tower_layer/trait.Layer.html) can wrap that service. The bounded transport already decides admission before dispatch. A router adapter can report immediate readiness when the transport owns capacity. A standalone capacity-limited wrapper would need to reserve a slot during poll_ready and consume it on the same instance in call. Waiting there on the connection reader would violate immediate overload rejection. This release exposes synchronous pre-dispatch hooks only. It ships no Tower dependency or Tower implementation.
