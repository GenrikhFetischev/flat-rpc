# 05 · Browser acceptance and preview

Provide one command that regenerates code, builds the demo, starts a loopback Rust listener on an available port, runs a headless browser, and shuts down both processes even on failure. Keep the process-pipe test as a faster independent check.

## Browser acceptance

- [ ] Execute the [release scenario](README.md#release-scenario) in Chromium. Assert socket count, request route, call ID and completion order. Use a server barrier to force ordering.
- [ ] Abort one call, deliver its late response and prove a new call succeeds. Disconnect during two pending calls. Both reject and no messages are replayed.
- [ ] Enable reconnection and lose a reply after a write commits. Confirm the write executes once, calls during backoff fail immediately and the next connection starts fresh.
- [ ] Inject malformed and oversized frames and verify the connection policy. A second client remains usable.
- [ ] Add the command to CI with a bounded timeout. Collect failure traces with request IDs and routes, excluding payloads.

## Preview gate

- [ ] Run 10,000 calls with a recorded seed, a bounded concurrency schedule and injected errors. Record environment, versions, latency distribution, failures by code, peak queue bytes and final pending counts.
- [ ] Require zero unexpected outcomes, no unresolved calls after the configured deadlines plus a documented scheduling tolerance, zero leaked entries, and no observed limit violations.
- [ ] Publish quickstart, support matrix, protocol version, untrusted-input handling and host responsibilities, and migration notes. Ask an unfamiliar developer to add a third method without editing generated code.
