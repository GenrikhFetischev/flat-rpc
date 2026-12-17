# Generating a browser client and Rust server

## December 2026 findings

The [26.12.11 release](https://github.com/google/flatbuffers/releases/tag/v26.12.11) worked locally with the [Rust runtime 26.12.11](https://docs.rs/flatbuffers/26.12.11/flatbuffers/), [reflection 0.1.0](https://docs.rs/flatbuffers-reflection/0.1.0/flatbuffers_reflection/) and [npm runtime 25.9.23](https://www.npmjs.com/package/flatbuffers/v/25.9.23). These independently pinned versions passed the [notes test](../examples/notes/check.sh) on macOS ARM64. This is evidence for the tested tables only.

The [TypeScript object API](https://flatbuffers.dev/languages/typescript/) supplies pack and unpack. The [Rust reader](https://flatbuffers.dev/languages/rust/) verifies the request before unpacking. We generated both with --gen-object-api. In the local trial, notes.fbs and schema.fbs produced different TS export layouts for namespace notes. The fixture fixes the filename at schema.fbs. Resolve exports explicitly before accepting arbitrary layouts.

[Rust 1.75 introduced async trait methods](https://blog.rust-lang.org/2023/12/21/async-fn-rpit-in-traits/). The example uses static dispatch and a current-thread executor. A multithreaded adapter may need an explicit Send bound on returned futures. Keep executor choices out of handlers.

## Let flatc resolve the contract

FlatBuffers [service declarations](https://flatbuffers.dev/schema/) pair each method with request and response tables. The [compiler](https://flatbuffers.dev/flatc/) supports Rust and TypeScript output and documents language-dependent gRPC support. Generate payload bindings with flatc and keep WebSocket calls and dispatch in flat-rpc. A gRPC stub would assume a different transport contract.

From examples/notes, the tested compiler commands are

```sh
flatc --version
flatc -b --schema -o generated schema.fbs
flatc --rust --ts --gen-object-api -o generated schema.fbs
```

The generator reads schema.bfbs through the reflection crate. The upstream contract is [reflection.fbs](https://github.com/google/flatbuffers/blob/master/reflection/reflection.fbs). Schema.services is sorted. Each Service has a name and calls, and each RPCCall references both table definitions. Schema.root_table is optional. This makes discovery independent of a hand-maintained union and suggests a rootless schema can work.

Both methods worked without a root. Next verify included tables from another namespace. Check the generated imports and Rust reader functions by compiling a round trip for each method. Repeat with reordered declarations. Reject malformed input before writing bindings and preserve compiler diagnostics.

## Separate dispatch from correlation

[JSON-RPC 2.0](https://www.jsonrpc.org/specification) identifies the operation by method and pairs responses with requests by ID. Adopt those semantics for binary messages. Route by the schema name, for example `notes.Notes.Get`. Store the expected decoder with each pending ID. Both Get and Exists accept NoteKey, so its type cannot select a handler. Even two concurrent Get calls need distinct IDs.

[gRPC distinguishes unary calls from streaming](https://grpc.io/docs/what-is-grpc/core-concepts/). Start with a Promise per browser call and an async Rust handler returning a Result. Complete each pending call once on success, error, timeout or disconnect. Test reversed replies, then an application error followed by a successful call on the same connection. Reject streaming declarations until the runtime defines stream completion and cancellation.

## Local dependency review · 2026-12-17

Checked both Cargo manifests and lockfiles, the notes npm manifest and lockfile, project-local flatc, both CLI generation targets, and workflow actions. There are no Git submodules. The adjacent Rust projects are not path dependencies.

- Rust and Cargo 1.100.1, rustup 1.29.4. Both Cargo update dry runs reported zero further compatible updates after refresh. Direct versions were checked against crates.io.
- The [reflection crate](https://crates.io/crates/flatbuffers-reflection/0.1.0/dependencies) constrains its internal reader to FlatBuffers 25.x (locked 25.12.19). The separately built notes server uses 26.12.11. Keep these versions independent.
- [Node 26 LTS](https://nodejs.org/en/about/previous-releases) 26.15.1, npm 12.2.3, TypeScript 7.0.2 and npm flatbuffers 25.9.23 passed the example locally. npm outdated returned no entries and npm audit reported zero known issues for the example.
- The CLI and generated adapter builds, malformed-input checks, process round trips and [alignment comparison](specs/01-wire.md) passed locally. The comparison covers generated TypeScript accessors. Cross-language frame codecs are still pending.
