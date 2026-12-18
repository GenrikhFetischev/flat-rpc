# 0.2 implementation backlog

[Parity specification](specs/08-parity.md) · [Release gates](specs/07-quality.md#release-train) · [Earlier backlog](backlog.md)

The [milestones](https://github.com/GenrikhFetischev/flat-rpc/milestones) group the work. [Distribution readiness #27](https://github.com/GenrikhFetischev/flat-rpc/issues/27) carries forward into G9.5. Its historical title does not require publishing 0.1.0. Start up to three independent implementation tickets in separate worktrees. After each merge, check the native GitHub blockers and open PRs before filling a free slot. Keep one PR per ticket. Coordinate shared workflow and manifest changes before merging. Each issue includes tests and a runnable example for public changes. Publishing requires a separate approval. G6.3, G9.4 and G9.5 require maintainer or participant involvement.

## G0 [#59](https://github.com/GenrikhFetischev/flat-rpc/issues/59) · Release recovery and CI

| ID | Slice | Blocked by | Acceptance |
| --- | --- | --- | --- |
| G0.1 [#60](https://github.com/GenrikhFetischev/flat-rpc/issues/60) | Resume partial registry releases | — | Rehearse a partial Cargo and npm release without uploading. Verify content before skipping, halt on conflicts, honor rate limits and verify the final set. Preserve approval and OIDC. |
| G0.2 [#61](https://github.com/GenrikhFetischev/flat-rpc/issues/61) | Reconcile beta evidence and CI tiers | — | Audit #18 and #27 against published artifacts. Correct outdated registry and support notes. Separate PR, main, scheduled and release checks and show required checks fail closed. |

## G1 [#62](https://github.com/GenrikhFetischev/flat-rpc/issues/62) · Shared contracts and generation

| ID | Slice | Blocked by | Acceptance |
| --- | --- | --- | --- |
| G1.1 [#63](https://github.com/GenrikhFetischev/flat-rpc/issues/63) | Extend the compiler with role selection | — | Test client, server and both via CLI, TOML and additive Cargo APIs. Preserve existing defaults, struct literals, output paths and BFBS behavior. Reject collisions before writes. |
| G1.2 [#64](https://github.com/GenrikhFetischev/flat-rpc/issues/64) | Share wire fixtures and transport contracts | — | Define complete-message contracts and shared fixtures for shifted buffers, invalid frames, request ordering and error metadata. Prove wire v1 bytes unchanged. |

## G2 [#65](https://github.com/GenrikhFetischev/flat-rpc/issues/65) · JavaScript responder

| ID | Slice | Blocked by | Acceptance |
| --- | --- | --- | --- |
| G2.1 [#66](https://github.com/GenrikhFetischev/flat-rpc/issues/66) | Generate JavaScript responder contracts from TypeScript | G1.1 | Compile plain handlers, class instances and promises against generated descriptors. Test naming collisions and request verification. Ensure caller imports exclude responder modules. |
| G2.2 [#67](https://github.com/GenrikhFetischev/flat-rpc/issues/67) | Dispatch JavaScript calls in memory | G2.1,G1.2 | Demonstrate typed registration, duplicate rejection, middleware order, isolated identity and application errors through a framed in-memory round trip. Reject invalid output safely. |
| G2.3 [#68](https://github.com/GenrikhFetischev/flat-rpc/issues/68) | Bound JavaScript concurrency and lifecycle | G2.2 | Exercise per-method, connection and instance limits, slow writes, timeouts, ignored aborts, hooks, shutdown and stats. Confirm a timed-out promise retains its slot until settlement. |

## G3 [#69](https://github.com/GenrikhFetischev/flat-rpc/issues/69) · JavaScript host adapters

| ID | Slice | Blocked by | Acceptance |
| --- | --- | --- | --- |
| G3.1 [#70](https://github.com/GenrikhFetischev/flat-rpc/issues/70) | Integrate Node.js WebSocket hosting | G2.3 | Run standalone and existing HTTP upgrade flows. Test origin policy, authentication before admission, backpressure, optional heartbeat and close isolation. |
| G3.2 [#71](https://github.com/GenrikhFetischev/flat-rpc/issues/71) | Integrate Bun WebSocket hosting | G2.3 | Run Notes using native callbacks. Exercise denied upgrades, shared handlers, dropped writes, drain without duplicate sends and cleanup. |
| G3.3 [#72](https://github.com/GenrikhFetischev/flat-rpc/issues/72) | Integrate Deno WebSocket hosting | G2.3 | Exercise native upgrade responses, authentication, buffered bytes, decoded limits, closure and concurrent requests with the shared suite. |
| G3.4 [#73](https://github.com/GenrikhFetischev/flat-rpc/issues/73) | Integrate Workers and active Durable Objects | G2.3 | Exercise WebSocketPair on a pinned Workers runtime and active Durable Objects. Verify bounded owned queues and origin checks. Document opaque buffers and excluded hibernation. |

## G4 [#74](https://github.com/GenrikhFetischev/flat-rpc/issues/74) · Rust caller

| ID | Slice | Blocked by | Acceptance |
| --- | --- | --- | --- |
| G4.1 [#75](https://github.com/GenrikhFetischev/flat-rpc/issues/75) | Build the Rust caller runtime | G1.2 | Introduce flat-rpc-client with bounded pending state, typed errors, cancellation, stats and interceptors. Test first poll, drop, queue removal, late replies and ID exhaustion with a deterministic transport. |
| G4.2 [#76](https://github.com/GenrikhFetischev/flat-rpc/issues/76) | Generate Rust clients and test in memory | G4.1,G1.1 | Compile aggregate and individual clients with borrowed and owned requests and awaitable options. Exercise a framed Rust round trip. Verify facade paths, aliases and client-only dependency isolation. |

## G5 [#77](https://github.com/GenrikhFetischev/flat-rpc/issues/77) · Rust WebSocket client

| ID | Slice | Blocked by | Acceptance |
| --- | --- | --- | --- |
| G5.1 [#78](https://github.com/GenrikhFetischev/flat-rpc/issues/78) | Connect Rust clients over WebSocket and TLS | G4.2 | Test a managed Tokio driver, accessible custom driver, cloned handles, verified Rustls, private roots, restricted headers and explicit close. Reject invalid certificates. |
| G5.2 [#79](https://github.com/GenrikhFetischev/flat-rpc/issues/79) | Exercise Rust connection recovery | G5.1 | Test state observation, optional heartbeat, fresh credentials, retry limits for connections, group cancellation and close during backoff. Drop a committed reply and prove no call replay. |

## G6 [#80](https://github.com/GenrikhFetischev/flat-rpc/issues/80) · JavaScript and native CLI distribution

| ID | Slice | Blocked by | Acceptance |
| --- | --- | --- | --- |
| G6.1 [#81](https://github.com/GenrikhFetischev/flat-rpc/issues/81) | Generate runnable ESM and declarations | G2.2 | Generate JS payloads, adapters and declarations for each role. Run without TypeScript installed. Check declarations and NodeNext imports separately. Keep original TypeScript output. |
| G6.2 [#82](https://github.com/GenrikhFetischev/flat-rpc/issues/82) | Package isolated runtime exports | G6.1,G3.1,G3.2,G3.3,G3.4 | Verify packed runtime subpaths in each host with tested FlatBuffers peer ranges. Check browser imports without Node dependencies or WebSocket globals. |
| G6.3 [#83](https://github.com/GenrikhFetischev/flat-rpc/issues/83) | Verify registry names and first-publication access | — | Record availability, ownership, permissions and bootstrap plan for the new Rust crate, npm launcher and platform packages. Resolve executable naming with the existing npm shim. Never record secrets. |
| G6.4 [#84](https://github.com/GenrikhFetischev/flat-rpc/issues/84) | Provision native CLI and flatc on five targets | G6.3,G6.1 | Verify macOS and Linux x64 and ARM64 plus Windows x64. Resolve Linux ARM64 flatc provenance. Test npm discovery without Cargo or overrides, corrupt artifacts, cold installs and offline reuse. |
| G6.5 [#85](https://github.com/GenrikhFetischev/flat-rpc/issues/85) | Rehearse synchronized multi-package delivery | G6.4,G6.2,G5.2 | Dry-run version checks, dependency order, platform packages before launcher, provenance, checksums, SBOM, notices, vulnerability scans and restart after interruption. Pin actions and limit permissions. |

## G7 [#86](https://github.com/GenrikhFetischev/flat-rpc/issues/86) · Developer tools

| ID | Slice | Blocked by | Acceptance |
| --- | --- | --- | --- |
| G7.1 [#87](https://github.com/GenrikhFetischev/flat-rpc/issues/87) | Protect generated outputs with manifests | G1.1 | Track hashes, inputs and paths. Check obsolete outputs without writes, preserve modified files and prevent cleanup outside the owned output tree including symlink escapes. |
| G7.2 [#88](https://github.com/GenrikhFetischev/flat-rpc/issues/88) | Regenerate bindings in watch mode | G7.1 | Exercise include changes, bursts, deletion and recovery from invalid schemas. Preserve prior valid outputs and unchanged timestamps. |
| G7.3 [#89](https://github.com/GenrikhFetischev/flat-rpc/issues/89) | Report schema compatibility and JSON diagnostics | G1.1 | Compare both upgrade directions using flatc and RPC signatures. Test additive changes, route removals, renames and stable diagnostic fields including source positions where available. |
| G7.4 [#90](https://github.com/GenrikhFetischev/flat-rpc/issues/90) | Scaffold runnable applications | G6.2,G5.2 | Test interactive and scripted init for all four pairings. Exercise WebSocket and applicable in-memory templates, verification commands and refusal to overwrite. |

## G8 [#91](https://github.com/GenrikhFetischev/flat-rpc/issues/91) · Interoperability and qualification

| ID | Slice | Blocked by | Acceptance |
| --- | --- | --- | --- |
| G8.1 [#92](https://github.com/GenrikhFetischev/flat-rpc/issues/92) | Run the interoperability and upgrade matrix | G6.5,G7.4,G7.3 | Run two caller languages against five responders plus real browsers, packed isolated consumers and both published beta upgrade paths. Include native CLI init, host and compiler version checks. |
| G8.2 [#93](https://github.com/GenrikhFetischev/flat-rpc/issues/93) | Exercise malformed inputs and endurance | G8.1 | Add bounded PR properties, scheduled fuzzing and calibrated endurance scenarios. Archive minimized failures, resource peaks and cleanup evidence. |
| G8.3 [#94](https://github.com/GenrikhFetischev/flat-rpc/issues/94) | Publish reproducible performance comparisons | G8.1 | Measure equivalent WebSocket workloads across all five encodings. Publish raw results, environment, latency distributions, throughput, memory, sizes and limitations. |

## G9 [#95](https://github.com/GenrikhFetischev/flat-rpc/issues/95) · Documentation and supported release

| ID | Slice | Blocked by | Acceptance |
| --- | --- | --- | --- |
| G9.1 [#96](https://github.com/GenrikhFetischev/flat-rpc/issues/96) | Migrate versioned documentation and automate Pages | — | Preserve existing URLs, branding and beta instructions in VitePress. Check links, builds and examples on PRs. Deploy reviewed main changes to Pages with separate Next content. |
| G9.2 [#97](https://github.com/GenrikhFetischev/flat-rpc/issues/97) | Build the browser playground | G9.1,G6.1 | Use pre-generated schemas and an in-memory responder. Inspect code, editable requests, binary frames, sizes, errors and timeouts in a browser without external execution. |
| G9.3 [#98](https://github.com/GenrikhFetischev/flat-rpc/issues/98) | Demonstrate interchangeable Notes Workspace backends | G7.4 | Run the same browser and Rust CLI operations against either backend. Cover authenticated users, CRUD, search, authorization, error recovery and request inspection. |
| G9.4 [#99](https://github.com/GenrikhFetischev/flat-rpc/issues/99) | Verify tutorials and onboarding | G9.1,G9.3,G8.1 | Execute all pairings and host guides from isolated artifacts. Document APIs, CLI, operations, migration, deprecation and supported versions. Record an unfamiliar developer’s first-call time against five minutes. |
| G9.5 [#100](https://github.com/GenrikhFetischev/flat-rpc/issues/100) | Qualify the first supported 0.2 release | G7.2,G8.2,G8.3,G9.2,G9.4 | Collect Q104 evidence, resolve remaining beta and distribution gates and verify release ownership. Require explicit publication approval. Verify registries and OIDC before retiring fallback credentials and promoting stable docs. |
