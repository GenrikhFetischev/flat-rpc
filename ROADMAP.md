# flat-rpc roadmap

See the [preview specs](docs/specs/README.md) for contracts and acceptance checks, the [release train](docs/specs/07-quality.md#release-train) for version gates and the [backlog](docs/backlog.md) for implementation order.

**Goal** — Generate Rust and JavaScript clients and servers from one standard FlatBuffers schema. Each connection supports unary calls in one direction on wire v1.

## Next release

[0.1.0-beta.1](https://github.com/GenrikhFetischev/flat-rpc/releases/tag/v0.1.0-beta.1) is the published baseline. The next development line is 0.2.0. Follow the [parity specification](docs/specs/08-parity.md) and [G0–G9 backlog](docs/parity-backlog.md).

| Stage | Outcome |
| --- | --- |
| G0–G1 | Resumable releases, shared contracts and additive role selection |
| G2–G5 | JavaScript responders on four hosts, Rust callers, TLS and recovery |
| G6–G7 | Native CLI, ESM, scaffolding, watch mode and evolution checks |
| G8–G9 | Interoperability evidence, performance, versioned docs and Notes Workspace |

Server push and streaming remain deferred. The [1.0 gates](docs/backlog.md#f--100--stable-interoperability) still require an external pilot and independent upgrades. The original milestone checklist below records the preview plan and does not track current issue completion.

## Implementation status

[Research and version choices](docs/research.md) led to a change in sequence. Source schemas and precompiled BFBS now share one service model. See the [migration guide](README.md#migrate-from-the-handwritten-compiler). The [notes fixture](examples/notes) now compiles both targets and runs unary calls over process pipes. The [wire conformance test](examples/notes/conformance.mjs) exercises both codecs over stdin and stdout. The [browser test](examples/notes/browser.mjs) now runs two clients against the Rust listener over persistent WebSockets.

The WebSocket client supports opt-in reconnection without replay. The browser test drops a committed write reply and reads the saved note after recovery. The [benchmark](examples/notes/perf/README.md) records load and format comparisons.

## The demo that drives the work

Build a small shared notes service in `examples/notes`. Start with this contract.

```fbs
namespace notes;

table NoteKey { key:string; }
table Note { key:string; text:string; }
table NoteStatus { exists:bool; }

rpc_service Notes {
  Get(NoteKey):Note;
  Exists(NoteKey):NoteStatus;
}
```

Seed one note. A browser asks for both methods concurrently using the same key. The server deliberately replies in reverse order. Then the browser requests a missing note, handles a typed error, and successfully calls the server again.

This tiny scenario catches three independent bugs that a ping example misses. Both methods share an input type, responses can arrive out of order, and a failed call must leave the connection usable. The RPC schema needs no root envelope or routing union.

**Success means** a new user can run the demo from a clean checkout with one documented command after installing listed prerequisites. Adding a third method requires only a schema edit, regeneration, and a handler. Nobody edits generated code or maintains a second list of payload variants.

## M0 · Establish a baseline

- [x] Pin compiler and runtimes and compile both outputs in the notes fixture.
- [x] Check repeated generation across processes on the BFBS path.
- [x] Reject malformed BFBS, invalid source schemas and ambiguous generated names without overwriting existing output.
- [x] Verify the workflow on a clean hosted runner and complete the [retirement checks](docs/specs/06-distribution.md#legacy-retirement).

## M1 · Decide what goes on the wire

Use the working fixture as the baseline. Record the decisions, examples, and rejected options in [the wire spec](docs/specs/01-wire.md) before expanding either generator.

- [x] **Schema input.** Generate a binary schema with flatc and read it from Rust. Check services, method signatures, namespaces, includes, defaults, enums, vectors, and source diagnostics against fixtures. Use reflection for new features.
- [ ] **Message format.** Prototype a library-owned envelope carrying a FlatBuffer payload. Compare it with a generated union envelope for extra copies, validation, and schema evolution. Use one complete message per transport frame.
- [x] **Method selection.** Route by fully qualified name in both generated targets.
- [ ] **Correlation.** Start with a fully qualified service and method name, such as `notes.Notes.Get`. Keep the request ID independent and unique among live calls on a connection. Renaming a method is a breaking change. Never derive routing from input types or declaration order.
- [ ] Specify version, message kind, request ID, method, success payload or error, size limits, and behavior for unknown versions, duplicate IDs, and malformed frames. Define which errors fail one call and which close the connection.

**Exit** — Rust and TypeScript read each other's checked-in request, success, and error frames. A table shared by two methods routes correctly. Reordering declarations leaves existing calls interoperable. Record whether old prototype consumers need a migration guide before replacing the envelope.

## M2 · Deliver the first working call

- [ ] Resolve schemas into one validated model shared by both generators. Check references, unsupported features, and name collisions after language-specific case conversion. Report the offending declaration.
- [ ] Generate a Rust trait per service with an instance receiver, typed requests, and a typed result. Keep task spawning in the adapter. Verify input before invoking handlers.
- [ ] Generate a TypeScript client per service with ordinary input objects and typed promises. Validate response kind and expected payload before decoding. Remove unchecked double casts from the public result path.
- [ ] Put framing, pending calls, and error handling in small reusable runtime modules. Generated code owns method-specific encoding, decoding, and dispatch. The transport moves complete binary messages and signals closure.
- [ ] Use an in-memory test adapter in each language and run a real TypeScript-to-Rust round trip over a minimal WebSocket adapter.

**Exit** — The notes scenario passes end to end in CI. A second service can also declare `Get` without a symbol or routing collision. Handlers receive no raw buffers and callers never construct an envelope.

## M3 · Make failures predictable — public preview

- [ ] Complete the [quality gates](docs/specs/07-quality.md), including two-sided validation and benchmarks against typed JSON and raw FlatBuffers.

- [ ] Support deadlines and local cancellation. Remove pending entries on every completion path. Ignore late replies safely. Document that local cancellation does not stop server work.
- [ ] Bound frame size, queued bytes, and concurrent calls. Expose configurable limits and predictable overload errors. Fail outstanding calls on disconnect. Never automatically replay writes.
- [ ] Separate application errors from protocol and transport failures. Provide stable error codes, safe messages, and hooks for request context, authorization, timing, and logging without payloads.
- [ ] Test malformed and truncated frames, unknown methods, duplicate responses, timeout races, slow consumers, and disconnects during concurrent calls. Exercise the browser demo in CI.
- [ ] Publish a quickstart, support matrix, and troubleshooting guide. Ask a developer unfamiliar with the code to add a method using only the docs.

**Exit** — Run 10,000 mixed calls including injected failures. Every promise settles within its configured deadline plus test tolerance, pending counts return to zero, queues stay bounded, and invalid input never panics the server. Document the load, environment, and results.

## M4 · Prove the value and stabilize 1.0

- [ ] Run one real integration outside the demo. Capture handwritten glue, mistakes, and upgrade friction. Fix the biggest recurring issue before freezing APIs.
- [ ] Repeat the preview benchmarks on pilot workloads and assess regressions against measured budgets.
- [ ] Test old clients with new servers and the reverse for supported additive changes. Document breaking changes, runtime and compiler compatibility, and the upgrade process.
- [ ] Verify clean installation of packaged CLI and runtimes in a fresh project. Verify dual MIT OR Apache-2.0 licensing, document release ownership, and dry-run packaging before publication.

**Exit** — A second project ships a compatible schema change without a coordinated deployment. The documented installation works without repository-local paths. Performance claims match published measurements. Keep the project in preview if the protocol still needs breaking changes.

## After the preview

Try a typed `NoteChanged` event with the pilot user. Define subscription lifetime, ordering, reconnect behavior, and slow-consumer handling before committing to streaming. Defer additional languages, custom serialization, and zero-copy APIs until a measured use case justifies them.

## Compatibility work before preview

- Test flatc namespace exports when the schema filename matches a namespace, included types, reserved names, and multiple services.
- Validate nested objects, vectors, optional values and 64-bit integers in both directions. Verify the [plain TypeScript and Rust mappings](docs/specs/04-codegen.md#preview-schema-matrix).
- Add an evolution check with flatc --conform plus separate service-route comparison. Track compiler and two runtime releases independently.
