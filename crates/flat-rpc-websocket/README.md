# Rust WebSocket adapter

Use `accept_server(stream, policy, &server, connection)` for a registered server and per-connection extensions. The adapter applies the server’s frame and dispatch limits. For a raw callback, run `accept(stream, policy, limits, dispatch)` once per connection on the local executor. The host supplies the stream, handshake policy (including origin and authentication checks) and service dispatcher. Apply TLS at the host when needed. The transport caps both WebSocket messages and fragments at the configured RPC frame limit.

See the [Notes listener](../../examples/notes/examples/websocket.rs) for the loopback example. From the repository root run `sh examples/notes/check.sh --browser`.
