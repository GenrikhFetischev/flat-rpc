# 01 · Unary frame draft

Version 1 requires no RPC handshake. One binary WebSocket message contains one complete frame. WebSocket fragmentation is transparent. Use little-endian unsigned integers. Reject frames larger than 1 MiB by default, including the header, route and padding. The limit is configurable. Enforce it before buffering where possible, otherwise immediately on delivery.

| Offset | Bytes | Meaning |
| --- | --- | --- |
| 0 | 1 | Version 1 |
| 1 | 1 | Kind 1 request, 2 success, 3 error |
| 2 | 2 | Route length N in bytes, 1–255 for requests, zero for replies |
| 4 | 4 | Caller-local call ID on this connection, 1 through 4294967295 |
| 8 | N | ASCII route matching the expression below |
| 8 + N | P | Zero padding, P = (8 − N mod 8) mod 8 |
| 8 + N + P | remainder | Body, without an additional size prefix |

Route grammar is `^[A-Za-z_][A-Za-z_0-9]*(\.[A-Za-z_][A-Za-z_0-9]*)+$`. Use the service's fully qualified schema name followed by a dot and the original method name. Both reply kinds echo only the call ID. Require bytes 2–3 to be zero on replies. Their body starts at byte 8. Select the success decoder from the pending call.

Each peer independently allocates outgoing IDs from 1 without reuse. An incoming request uses the remote caller’s ID space. A reply uses the local caller’s ID space. At exhaustion stop initiating calls, drain active calls and replace the connection. The preview only enables browser-initiated calls.

Reserve kinds 4 Event, 5 Cancel, 6 Stream item and 7 Stream end. Treat them as unsupported in v1. Define capability negotiation before enabling them.

Request and success bodies contain one ordinary FlatBuffer for the declared table. Pass the exact body slice to the decoder. Check that the route and all padding fit before slicing. Reject nonzero padding. Include padding in the size limit. Align the body relative to the frame start for every kind. When a received view starts at a nonzero offset, check the absolute body byteOffset. If it is not divisible by eight, copy the payload into a fresh aligned Uint8Array before using generated vector accessors. Use new Uint8Array(body) for this copy because a Node Buffer slice can share storage.

## Complete-message transport contract

A transport adapter delivers exactly one binary message per read, in send order. Reassemble fragments, preserve boundaries and reject text before delivery. Pass only the indicated view, including when a host reuses a larger buffer. Transfer ownership or copy before reusing storage. The runtime validates framing, handles routing and correlates replies.

| Operation | Rust responder | JavaScript caller |
| --- | --- | --- |
| Receive one message | Return `Some(Vec<u8>)` from `read` | Call `connection.receive(view)` |
| Submit one message | Await `write(bytes)` returning true | `Transport.send(bytes)` returns or resolves |
| Report a failed write | Return false | Throw or reject |
| Report connection loss | End reads with `None` | Call `connection.disconnected()` |

Write completion means local acceptance. Honor host backpressure and bound framework queues. Report observable queued bytes through JavaScript `bufferedAmount`. Stop delivery on close and release host resources. Reconnection creates fresh runtime state without replay.

Use one `RequestDecoder` per responder connection in Rust or JavaScript. Decode in delivery order before admission. Call IDs on requests must increase strictly, including across rejected calls. Allow gaps because cancellation can prevent transmission. Close on decode failure, including replies in the request direction. Callers allow replies to arrive out of order and match them by call ID.

## Error replies

The framework owns the [RpcError root schema](../../protocol/schemas/errors.fbs). Applications need no additional declarations.

Code 0 means unspecified. Reserve 1–999 for framework errors and 1000–65535 for application errors. Preserve unknown framework codes as RemoteUnknown with their original number. Applications can supply an optional serialized FlatBuffer in details. The application owns its schema. Retry guidance is advisory and never triggers automatic replay. Limit message to 4096 UTF-8 bytes excluding the FlatBuffers string terminator and details to 65536 vector bytes. Both limits are inclusive. Enforce the configured whole-frame limit independently, including framing and serialization overhead. Exceeding either field limit on input is invalid error encoding. Reject outbound violations before sending.

| Code | Name | Meaning |
| --- | --- | --- |
| 1 | UnknownMethod | No such route |
| 2 | InvalidRequest | Invalid payload for the chosen handler |
| 3 | Reserved | Application errors use their own range |
| 4 | Overloaded | Server admission limit reached |
| 5 | Internal | Unexpected failure, generic message only |

Oversized frames, invalid call IDs, invalid headers, invalid error encoding, unsupported kinds, wrong direction, and unsupported versions terminate the connection. A valid header with an undecodable request produces InvalidRequest. A malformed success payload fails that call with InvalidResponse. Late replies follow [client rules](02-client.md).

## Canonical v1 fixtures

The [corpus](../../protocol/fixtures/README.md) fixes the request and reply prefixes and gives one valid serialization for each body. Get uses 56 bytes, Note 64, Exists 28 and the structured application error 96 including serialized details.

## Decision from the notes experiment

These measurements describe the earlier draft with routes on replies and raw error text. Use the canonical fixtures above for current sizes.

Use the aligned header for the first codec implementation. The [comparison](../../examples/notes/compare.mjs) packs the same serialized body into each candidate. Run it with the notes check script. Totals include the body and exclude WebSocket overhead.

| Case | Body | Original | Aligned | FlatBuffers envelope |
| --- | ---: | ---: | ---: | ---: |
| Get request | 32 | 55 | 56 | 96 |
| Note reply | 56 | 79 | 80 | 120 |
| Exists reply | 20 | 46 | 52 | 88 |
| Application error | 14 | 37 | 38 | 80 |
| Note with 64 KiB text | 65580 | 65603 | 65604 | 65644 |

The 15-byte Get route placed a double vector payload at offset 23. The generated TS samplesArray() raised RangeError. Padding moved the payload to 24 and the accessor succeeded. The aligned header saved 36–42 bytes against the [outer table](../../examples/notes/comparison.fbs) in these cases. Both encoders copy the prebuilt body once into the enclosing buffer with adequate capacity. Neither requires a per-service payload union. The table supports additive fields through flatc. The fixed layout requires two hand-maintained parsers and an explicit version change for incompatible extensions. This experiment measured bytes, not throughput or a union-specific encoder.

## Acceptance

- [x] Commit golden Get request, Get success, Exists success and Application error bytes plus a human-readable description of each.
- [x] Both languages decode the same values and reproduce the canonical fixture encoding. FlatBuffers writers may differ in layout, so compare decoded payload values separately from header bytes.
- [x] Exercise every truncated header length, zero ID, nonzero reply route length, reserved kinds, bad lengths, truncated and nonzero padding, invalid route, invalid UTF-8, unknown kind, and exactly-at-limit and over-limit messages. No panic or unchecked length allocation.
- [x] Document the envelope comparison and chosen layout in this spec. Any incompatible layout change after preview needs a new version.
