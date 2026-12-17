# 02 · TypeScript calls

Expose a connected client with a unary function compatible with the existing injected call adapter. Extend it with an optional third parameter. Generated methods accept options last.

```ts
type CallOptions = { signal?: AbortSignal; timeoutMs?: number };
type Unary = (route: string, data: Uint8Array, options?: CallOptions) => Promise<Uint8Array>;
const note = await notes.get({ key: "hello" }, { signal, timeoutMs: 2000 });
```

One connection owns one pending map across all services. Allocate IDs monotonically from 1 in send order. Never reuse IDs. At exhaustion reject new calls, drain pending calls and close. A new connection starts fresh.

1. Reject disconnected, already aborted, invalid deadline, or over-capacity calls before sending. Default timeout is 10 seconds. A per-call value overrides the client default. Accept integer milliseconds from 1 through 2147483647.
2. Register the ID, route, deadline timer and abort listener before send. A synchronous send exception must take the same cleanup path as an async failure.
3. On the first terminal event remove the entry, timer and listener before settling the promise. Local timeout and abort do not imply server cancellation.
4. Ignore well-formed replies for retired IDs. A never-issued ID is a protocol failure. On close reject all pending calls and prevent new sends. Never replay requests.

Use one exported RpcError with a stable code and optional remote code. Keep wire errors distinct from local Aborted, Timeout, Disconnected, Capacity, InvalidResponse, Protocol and IdExhausted errors. Use configurable hard limits. Default to 64 pending calls and 4 MiB buffered outbound bytes per connection. Reject before enqueueing when the next frame would exceed either bound.

## Connection loss

Disable automatic WebSocket reconnection by default. When enabled, use exponential backoff with jitter and a configurable attempt limit. Report connection lifecycle events. Explicit close stops reconnection. Reject new calls immediately while disconnected or reconnecting.

Calls that may have been sent have an unknown outcome if the connection drops before a reply. Distinguish this from rejection before sending. Never retry automatically, including when a remote error carries retry guidance. Give each new connection its own pending map and ID counter. Ignore callbacks from previous connections.

## Acceptance

- [ ] Disconnect after a simulated write commits. Verify an unknown outcome, no replay, immediate rejection during backoff, and successful fresh calls. A stale reply for ID 1 cannot resolve ID 1 on the new connection.
- [ ] With a controlled clock, verify default-off behavior, attempt limits, lifecycle events and explicit close during backoff.

- [ ] A fake transport returns two same-route replies in reverse order and two different routes sharing a request type. Every caller receives its own value.
- [ ] With a controlled clock, race abort, timeout, response, send failure and close. Verify exactly one settlement and zero retained timers, listeners and entries.
- [ ] Start the counter near exhaustion. Test duplicate and late replies, an unknown future ID, and capacity recovery after completion.

## Generated client surface

Expose client.notes.get(request, options) and client.safe.notes.get(request, options). The default rejects on RPC failure. The safe variant returns a discriminated union of { ok: true, value } and { ok: false, error }. Both use the same unary implementation and client interceptors.

- [ ] Exercise success, application error, timeout and disconnect through both surfaces. Assert one transport call and one interceptor invocation per request.
