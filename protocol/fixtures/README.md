# Wire v1 fixture corpus

These are independent binary messages for the [wire contract](../../docs/specs/01-wire.md). Each starts at byte zero. The first eight bytes are hexadecimal below. A request adds its ASCII route and zero padding. Reply bodies start immediately after the prefix.

| File | Header | Body offset | Body bytes | Total | Expected value |
| --- | --- | ---: | ---: | ---: | --- |
| get.bin | 01 01 0f 00 01 00 00 00 | 24 | 32 | 56 | Call 1, notes.Notes.Get, one zero pad byte, NoteKey with key hello |
| note.bin | 01 02 00 00 01 00 00 00 | 8 | 56 | 64 | Call 1, Note with key hello and text Hello from Rust |
| exists.bin | 01 02 00 00 02 00 00 00 | 8 | 20 | 28 | Call 2, NoteStatus with exists true |
| error.bin | 01 03 00 00 03 00 00 00 | 8 | 88 | 96 | Call 3, RpcError with code 1000, message missing note, details containing NoteKey with key absent, retry_after_ms zero |

Use the [Notes schema](../../examples/notes/schema.fbs) and [error schema](../schemas/errors.fbs). Match framing byte for byte. Compare decoded values across independent FlatBuffers writers because equivalent tables may have different layouts.

## Negative and boundary vectors

Read [cases.json](cases.json) as independent recipes. Each truncated header keeps the first indicated number of bytes of get.bin. Each invalid case starts with a fresh copy of the named .bin file. Either keep only the first keep bytes or overwrite at the zero-based offset with the decoded hex bytes. All these cases must terminate the connection.

For each boundary, accept the first size and reject the second as a connection error under default limits. Generate the large inputs in memory.

- Message uses application code 1000 and 2048 copies of é (U+00E9). Append one ASCII x for the oversized case.
- Details uses application code 1000 and the indicated count of opaque zero bytes. This tests the framework limit before application parsing.
- Frame uses a Note reply with key hello and 1048524 ASCII x characters as text in the pinned TS writer. Append one zero byte to exceed the frame limit. Other writers can adjust text length to achieve the same total.

## Reproduction

Run `sh examples/notes/check.sh` from the repository root. CI checks the pinned TS writer against the committed bytes and independently verifies prefix literals and payloads in Rust. Codec rejection tests consume these recipes in A3 and A4. To refresh after an intentional protocol change, run `cd examples/notes && node compare.mjs --write` after generating bindings, review the binary changes and rerun the full check.

## Complete-message conformance

Run `cargo test -p flat-rpc-core --test wire` and `npm test -w flat-rpc` from the repository root. Both suites consume these additional fields in [cases.json](cases.json).

- `shifts` gives the start offsets for views of golden, malformed and metadata frames. Keep one extra byte after the view so an accidental read to the end of storage is observable.
- Each `requests` row starts a fresh responder connection. Replace bytes 4–7 of get.bin with each ID in little-endian order. Accept the first `accepted` messages. Any remaining message terminates the connection.
- `metadata.hex` is one complete error reply for call 1. Its unknown framework code, opaque details and maximum unsigned retry delay must survive decoding. Re-encode the frame using its original body and compare every byte.
