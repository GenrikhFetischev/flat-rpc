# flat-rpc-client

A transport-independent Rust caller for unary v1 calls. Build a connection and
its driver with `Connection::builder().build()?`. Clones share IDs, limits and
statistics. Poll calls and the driver concurrently on your executor.

* Await `connection.call("notes.Notes.Get", request_bytes)` for the raw success
  body. The generated client must verify the table and return InvalidResponse
  on failure. Set a per-call timeout with `.timeout(duration)`. Whole
  milliseconds from 1 to 2147483647 are valid. The default is ten seconds.
  Use the builder's timer factory to supply an executor clock if needed.
* A driver takes complete frames with `next().await`. Take a frame only when
  ready to start transmitting, in order. Call `sent()` after the write finishes.
  Dropping an unfinished write signals failure. Pass complete replies into
  `receive`. A protocol failure closes the connection. Stop on None and drop the
  driver on transport loss. Async close ends local admission and waiting.
  The adapter owns physical socket shutdown and host-managed buffering.
* Dropping a call cancels local waiting. The optional tokio-util feature adds
  `cancellation_token`. The caller polls cancellation and deadlines before resuming hooks.
  The driver checks them again at write handoff and reply receipt. A settled
  reply takes precedence over later cancellation. Timers must wake their
  registered task when ready. Cleanup requires polling the call or driving
  the transport, with no background task in this crate.
  An already started write can still commit. No automatic replay occurs.
* Interceptors receive the route, borrowed request body and a single-use next
  future. The first registered hook wraps the rest. The deadline covers the
  chain. Pending admission precedes hooks, ID allocation follows them in queue
  order. The ID limit defaults to u32::MAX. Exhaustion drains pending frames.
* Per connection the defaults allow 64 pending entries, 1 MiB per frame and
  4 MiB total queued and transmitting bytes. Budget separately for encoding
  scratch, received frames, owned results and application middleware.
  Stats count the wire outcome once queued, or the middleware outcome
  when a hook returns without sending. Rejections and deadline expirations
  have separate counters. If shutdown interrupts a hook, the driver records
  whether transmission started even if the hook retained the wire result.
* Remote errors retain code, optional message and details, and advisory retry
  delay. Use `RemoteCode::from(code)` to classify unspecified (0), framework
  (1–999, including unknown values), and application (1000–65535) errors.
