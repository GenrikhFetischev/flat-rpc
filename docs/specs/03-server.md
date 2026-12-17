# 03 · Rust dispatch

Keep generated handlers typed and independent of WebSocket and Tokio types. The adapter owns connection state, scheduling and writes. The dispatcher selects a route, verifies bytes with the declared FlatBuffers reader, unpacks, invokes the handler and packs its result.

Use one reader and one bounded writer per connection. Admit requests in receive order, run handlers concurrently and reply in completion order. For the first adapter use a current-thread executor with local futures, matching the notes example. Add a compile test for Send requirements before offering a multithreaded adapter. Blocking work must stay off the reader.

Track the highest incoming request ID per connection independently of outgoing calls. IDs must strictly increase, allowing gaps. A repeated or decreasing request ID closes that connection before invoking another handler. Advance the high-water mark even when rejecting an otherwise valid call. Distinct connections have independent IDs.

Use configurable hard limits and reject excess work immediately. Default to 64 active handlers and 4 MiB of queued outbound frames per connection. Return Overloaded when no handler slot is available. If even an error cannot be queued, close the connection. Bound handler lifetime with a configurable 30-second default. On expiry drop the handler future and send Internal with a generic message. Dropping a future cannot undo effects. On disconnect release connection-owned tasks and buffers.

The writer budget includes the frame currently being written. If a completed result cannot fit, attempt a generic Internal reply because the handler may already have committed a change. Reserve Overloaded for work rejected before dispatch.

## Acceptance

- [x] Block Get with a test barrier. Exists completes first on the same connection. No timing sleeps.
- [x] Invalid bytes never reach a handler. Unknown routes, application errors and overload leave the next valid call usable.
- [x] Reject replayed IDs. Two connections using ID 1 both work. Simulate a stalled writer and verify the byte cap and cleanup.
- [x] Isolate handler failures and avoid returning internal diagnostics. Verify a failed handler cannot terminate the listener.

## Integration surface

Provide a server builder for service registration, configurable limits, middleware layers and the official WebSocket adapter. Expose a standalone router for existing servers. Investigate Tower compatibility before committing to a middleware interface.

Handlers take &self, a lightweight call context and typed input, returning a typed Result. The context exposes call ID, route, connection metadata, local execution deadline, local cancellation status and typed application extensions for identity and state. Authentication belongs to the host. A caller's local abort is invisible to the responder in v1.

- [x] Run one service through the builder and standalone router. Verify middleware can attach a typed identity, reject before dispatch and isolate concurrent call contexts.
