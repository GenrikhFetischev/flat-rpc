# Rust WebSocket adapter

Use `accept_server(stream, policy, &server, connection)` for a registered server and per-connection extensions. The adapter applies the server’s frame and dispatch limits. For a raw callback, run `accept(stream, policy, limits, dispatch)` once per connection on the local executor. The host supplies the stream, handshake policy (including origin and authentication checks) and service dispatcher. Apply TLS at the host when needed. The transport caps both WebSocket messages and fragments at the configured RPC frame limit.

See the [Notes listener](../../examples/notes/examples/websocket.rs) for the loopback example. From the repository root run `sh examples/notes/check.sh --browser`.

## Tokio caller recovery

With the client feature, configure the adapter before passing its connection to generated bindings.

```rust
let connection = flat_rpc_websocket::Client::new()
    .authorization(|| Ok(format!("Bearer {}", current_token())))
    .observe(|event| println!("{event:?}"))
    .heartbeat(std::time::Duration::from_secs(30))?
    .reconnect(3)
    .connect("wss://example.org/rpc").await?;
```

Supply a nonblocking token lookup and observer. The provider runs for every handshake. Events report an initial attempt of zero, then numbered retries with delays and sanitized reasons. An initial failure returns an error immediately. After a loss, retry delays range from half the ceiling to the ceiling, starting at 250 ms and doubling up to 30 seconds. Protocol violations are terminal. Each retry handshake has a 10-second deadline. A successful handshake resets the retry count. Closing the handle interrupts retries. Native Ping requires a matching Pong by the next interval. Both heartbeat and recovery default to off.

Existing handles and generated bindings share the replacement connection. Each call uses the connection active on first poll. Pending calls fail on disconnect and calls during backoff fail immediately. A write with an unknown outcome may have committed. The adapter never replays it. IDs and counters start fresh on each socket. With the facade's tokio-util feature, pass clones of one CancellationToken to several calls via cancellation_token to stop waiting for them together.
