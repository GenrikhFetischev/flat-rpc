# 06 · Workspace and distribution

The original preview targets below are extended by [0.2 distribution](08-parity.md#generation-and-packaging). Verify new crate and npm names before publication.

## Workspace

Use one repository with a Cargo workspace under crates/ and a TypeScript workspace under packages/. Add components when needed. Keep shared protocol schemas and fixtures under protocol/, runnable applications under examples/ and cross-language integration tests under tests/integration/.

- Rust applications depend on flat-rpc with optional websocket support. Provide flat-rpc-build for build scripts and flat-rpc-cli for standalone use. Share compiler and runtime internals where needed.
- Publish one npm runtime package. Expose transport adapters through subpaths such as flat-rpc/websocket. The root entry point must work without browser globals.
- Initially release first-party crates, npm artifacts and CLI together under one package version. Version the wire protocol independently. Third-party dependencies retain their own versions.

## Compiler resolution

Support cargo install flat-rpc-cli and npx flat-rpc generate. Resolve flatc in order.

1. Honor an explicit path. Report an incompatible version or missing executable directly.
2. Use a compatible compiler on PATH.
3. Reuse a verified pinned compiler from the local cache or download the pinned artifact for the host. Check its checksum against a trusted manifest shipped with the tool before execution. Fail closed on mismatch.

Offline mode permits local sources only. If none work, report the expected version and how to configure a local path. Runtime libraries never fetch tools.

## Acceptance

- [x] Install packaged Rust and TypeScript artifacts in clean consumers. Exercise Rust with and without WebSocket support and import the npm root without browser globals.
- [x] Test explicit path precedence, incompatible system versions, cold and warm caches, corrupted downloads, unsupported platforms and offline cache misses.
- [ ] Regenerate example bindings during builds. Commit protocol schemas, binary conformance fixtures and selected public API snapshots. Support both committed and build-generated consumer bindings through generate and generate --check.
- [x] Check first-party package versions together and test wire compatibility independently.

## Legacy retirement

- [x] Pass the [schema matrix](04-codegen.md#preview-schema-matrix), process round trips, browser integration and CLI diagnostics on the BFBS path. Test both direct BFBS and ordinary .fbs input through flatc.
- [x] Document migration from legacy root unions to service routing and the wire compatibility break. Preserve a recoverable Git revision before deleting legacy code.
- [x] Remove the handwritten Pest grammar, parser, legacy model, duplicated generators and unused dependencies. Retain the shared validated service model. Replace legacy-only tests with coverage of the supported CLI.
