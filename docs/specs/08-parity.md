# Rust and JavaScript parity

Agreed design for 0.2 across eight rounds (Q1–Q104). This document specifies target behavior. The [release train](07-quality.md#release-train) distinguishes published versions from planned work.

## Scope (Q1–Q3, Q9–Q10)

flat-rpc is a lightweight, type-safe RPC framework for Rust and JavaScript, powered by standard FlatBuffers, with generated clients and servers for both languages.

Continuously test all four caller and responder combinations. Official JavaScript server support includes Node.js, Bun, Deno and Cloudflare Workers from the first parity release. A Node-only demonstration is insufficient.

Keep one caller side and one responder side per connection. Extend the [browser preview](README.md) to additional hosts while preserving the [v1 direction rules](01-wire.md). Keep call state separate from dispatch so a future design can address symmetric RPC. Defer reverse calls on the same connection, streaming, subscriptions and events.

## Compatibility (Q4, Q7–Q8)

Keep wire v1 unchanged. Exercise the released 0.1.0-beta.1 TypeScript client against the new JavaScript server and the new Rust client against the released Rust server. Preserve source compatibility for existing generated consumers, handler implementations, CLI invocations and Cargo build scripts. Escalate any proposed exception for explicit review.

Generate all roles from one standard FlatBuffers service schema using the [shared compiler](../adr/0007-one-compiler-path.md). Select roles through compiler configuration. Keep transport and role declarations out of the schema.

## Behavioral parity (Q5–Q6)

- Rust callers follow the [TypeScript call semantics](02-client.md), including concurrent calls, typed errors, deadlines, local cancellation, interceptors, observation, bounded resources and optional [reconnection without replay](../adr/0005-reconnect-without-replay.md).
- JavaScript responders follow [Rust dispatch semantics](03-server.md), including typed concurrent handlers, verified input, deadlines, middleware, host-provided identity, application errors, observation and resource limits.
- Preserve [replaceable transports](../adr/0001-independent-rpc-components.md). Generated application code must remain independent of WebSocket and host-specific types.

## JavaScript server

### Registration and hosting (Q11–Q14, Q21)

Generate a service descriptor and a typed handler interface. Accept objects or compatible class instances. Support both fluent and imperative registration, rejecting duplicate services during setup. Handlers receive the request first and optional-to-use call context second. Accept synchronous values and promises. Document that blocking synchronous work stalls the event loop.

```ts
const server = createServer()
  .use(logging())
  .register(NotesService, {
    get(request) {
      return { key: request.key, text: "Hello" };
    }
  });
```

Keep standalone listener helpers in host-specific modules where supported. Provide adapters for existing hosts across all four environments. Keep host-specific HTTP upgrade types out of generated service contracts.

### Context and middleware (Q15–Q16, Q18–Q19)

Expose readonly id, route, signal, deadline, connection and state on CallContext. The AbortSignal reflects local handler cancellation, deadline expiry or disconnect. A caller abort is invisible in v1. Use closures, factories and typed state for dependencies. Provide no framework-managed injection container.

Async middleware receives (ctx, next) and can wrap execution. Enter server, service and method layers in that order, preserving registration order at each level. Unwind in reverse order. Allow service and method middleware in registration options.

### Errors and validation (Q17, Q20)

Throw ApplicationError with an application code and message to return an expected failure. Map unexpected exceptions and invalid handler results to generic Internal replies. Keep diagnostics local to server observers. Verify request bytes before handler invocation and validate response values before serialization, including plain JavaScript paths.

### JavaScript consumers (Q22)

Provide generated ESM JavaScript with matching TypeScript declarations. Consumers must be able to run it without installing TypeScript or configuring a TypeScript build. Retain the existing TypeScript source generation path.

## Rust client

### Generated calls (Q23–Q26)

Expose both an aggregate Client with service accessors and individual service clients such as NotesClient. Share the underlying connection across services. Use standard flatc object API types for requests and owned replies. Accept owned and borrowed requests without requiring a clone. Support direct await and a fluent per-call builder.

```rust
let client = Client::new(connection.clone());
let note = client.notes().get(&key).timeout(Duration::from_secs(3)).await?;
let notes = NotesClient::new(connection.clone());
let status = notes.exists(key).await?;
```

### Connection and cancellation (Q27–Q30, Q33)

Offer connect(url) and Connection::builder() with configurable timeouts, pending calls, frame size and buffered bytes. Inherit the [caller defaults](02-client.md). Standard native clients and connections are cheap to clone, Send and Sync. Clones share a physical connection, call IDs, pending map and limits.

Dropping an outstanding call future cancels local waiting, releases pending resources and retires its ID. Ignore well-formed late replies. Offer optional tokio_util::sync::CancellationToken integration for group cancellation. Neither mechanism cancels remote work in v1.

Expose state(), pending_count(), is_connected() and asynchronous close(). Explicit close provides deterministic shutdown. Dropping the last owning handle initiates best-effort cleanup.

### Errors and interception (Q31–Q32)

Return Result with a dedicated non-exhaustive ClientError enum. Preserve remote metadata and unknown outcomes on disconnect. Keep the existing responder RpcError distinct. Support asynchronous client interceptors shared across generated services through a client builder.

### Execution environments (Q34–Q35)

Keep the core and generated API independent of a particular executor. Provide an official Tokio WebSocket adapter. Keep future WASM support possible by confining native threading requirements to the relevant implementations. WASM support is deferred.

## Runtime and concurrency

### Admission and deadlines (Q36–Q40, Q48)

Admit in receive order, execute concurrently and reply in completion order. Preserve configurable v1 defaults per connection. Limit complete frames to 1 MiB, pending calls to 64, concurrent handlers to 64 and outbound buffering to 4 MiB. Default caller and handler timeouts are 10 and 30 seconds respectively. Validate configuration at construction and document memory costs. Automatic reconnection is off by default. Never automatically retry a call.

Add configurable connection and active-call limits per server instance. These do not coordinate across processes or Workers instances. Allow per-method concurrency caps and handler deadline overrides within hard server limits. Reject capacity excess immediately without a waiting queue. Return Overloaded for rejected requests and Capacity for local caller saturation.

On JavaScript handler timeout, abort the context, send one generic Internal error if possible and suppress late outcomes. Keep the concurrency reservation until the underlying operation settles, including after a disconnect for instance-wide accounting. Observe handlers that ignore cancellation. Timers cannot preempt synchronous JavaScript.

### Rust call lifecycle (Q41–Q43)

The official adapter starts one background driver per connection to coordinate bounded reads and writes. Expose the driver for advanced use. Before first poll a call has no ID, pending slot, deadline timer or transport activity. Remove cancelled queued requests and release their reservations before transmission. Once transmission might have started, the remote outcome may be unknown. Never reuse an allocated ID on that connection.

### Shutdown and isolation (Q44–Q46)

Offer immediate shutdown and a graceful mode where hosting permits. Stop accepting connections, reject new calls, drain active handlers and flush replies until the grace deadline. Then signal cancellation and close remaining connections. Expose per-connection cleanup on managed hosts.

Bound connection hooks and isolate their failures. Finish onConnect before admission. Run onDisconnect once per initialized connection. Unexpected handler failures affect only the call. Reserve connection failure for protocol violations, transport failures and unrecoverable connection state.

### Diagnostics (Q47)

Expose inexpensive statistics snapshots in both languages covering connection and active call counts, completed, failed, rejected and timed-out calls, and buffered bytes. Require no exporter. Exclude payloads and sensitive application data.

## Transport and lifecycle

### Messages and adapters (Q49–Q51, Q60)

Ship WebSocket (ws and wss) as the official network transport. Custom adapters deliver complete binary messages and handle fragmentation, message boundaries and transport lifecycle. Keep routing, framing, serialization and correlation in flat-rpc. Provide official in-memory adapters in both languages that exercise the full RPC path without a socket.

Use explicit flat-rpc/server, flat-rpc/node, flat-rpc/bun, flat-rpc/deno and flat-rpc/workers entry points. Avoid runtime detection and loading host dependencies from unrelated entry points.

### Establishing trust (Q52–Q55)

Use Rustls by default for the official Rust client WebSocket adapter. Verify certificates and hostnames, allow custom trust roots and support validated custom handshake headers. Protect protocol-controlled headers. Never include credentials in diagnostics.

The application owns authentication. Provide upgrade hooks for early rejection and pass authenticated connection state to handlers. Require explicit browser-origin policy on JavaScript server adapters. Handle missing Origin separately from disallowed origins. Origin does not establish identity. Document browser restrictions on handshake headers.

### Recovery and visibility (Q56–Q57, Q62)

Match the existing JavaScript reconnect behavior, including default-off, bounded exponential backoff with jitter and fresh state after reconnect. Reject calls while disconnected and never replay. Explicit close stops reconnection. Allow fresh credentials through an optional provider or connection factory.

Offer optional native Ping/Pong heartbeats where supported. Add no v1 heartbeat frames. Expose connection transitions, reconnect attempt information and sanitized close reasons. Cover connecting, open, backoff, closing and closed behavior while preserving the existing TypeScript state API.

### Host-specific boundaries (Q58–Q59, Q61)

Bound framework-owned queues on every host and use underlying backpressure signals when available. Document limits of visibility into host-managed buffers. Support ordinary Workers WebSockets and active Durable Objects. Defer hibernation and state restoration. Disable message compression by default where configurable, permit explicit opt-in where supported, enforce decoded message limits and document host-controlled compression.

## Generation and packaging

### Targets and outputs (Q63–Q67)

Select client, server or both separately with --rust-role, --ts-role and --js-role. Keep implicit Rust server and TypeScript client defaults. Support equivalent role and output fields under [rust], [typescript] and [javascript] in flat-rpc.toml. Explicit CLI values override configuration.

Split multi-role outputs into client, server and shared contracts with a unified entry point and one set of payload bindings. Preserve existing single-role paths and detect naming and output collisions before writing. Retain TypeScript source generation. Add --js for ready-to-use ESM JavaScript with matching .d.ts declarations and payload bindings from the same model. Require no consumer TypeScript setup. No CommonJS or standalone browser bundle target.

### Rust distribution (Q68–Q71)

Introduce flat-rpc-client alongside flat-rpc-server, with shared protocol primitives in flat-rpc-core. Keep the flat-rpc facade and default server behavior. Provide client, server, websocket, rustls, tracing and in-memory features. Client-only builds must exclude the server runtime. WebSocket features select adapters for enabled roles. Preserve the secure connection defaults above.

Use the unified facade for new explicitly configured projects. Permit a configurable Rust runtime path for renamed dependencies. Preserve existing generated paths for legacy configurations. Provide additive compiler configuration and a flat_rpc_build::configure() builder for selecting roles without breaking existing generate calls or public struct literals.

### npm distribution and installation (Q72–Q74)

Retain one ESM runtime package with isolated subpath exports including flat-rpc/testing. Keep Node-only dependencies optional for other hosts. Declare flatbuffers as a peer dependency with a tested range and verify clean installs.

Distribute verified native CLI artifacts through optional platform packages for macOS ARM64 and x64, Linux ARM64 and x64, and Windows x64. Support use through npm without a Rust installation. Preserve Cargo installation and the existing executable override. Confirm npm scope, ownership and package names before committing to names.

### Developer tools (Q75–Q77)

Provide interactive and noninteractive flat-rpc init for all four pairings, including schema, dependencies, configuration, a runnable example and a verification command. Offer WebSocket and in-memory templates where applicable. Never overwrite user files implicitly.

Add generate --watch for entry schemas and transitive includes. Debounce changes, preserve valid bindings on errors and avoid rewriting unchanged files. Track generator version, inputs, outputs and content hashes in a generation manifest. Report stale outputs in read-only --check mode. During regeneration, remove only previously tracked, unmodified obsolete files. Preserve user edits and report conflicts.

### Versioning (Q78)

Synchronize first-party crate, runtime, CLI and platform package versions through the pre-1.0 phase. Version the wire protocol independently and retain v1.

## Compatibility, verification and distribution

### Interoperability and evolution (Q79–Q82)

Run a shared conformance suite for both Rust and JavaScript callers against Rust, Node.js, Bun, Deno and Cloudflare Workers responders. Include real browser execution and Workers runtime tests. Test both supported directions against actual published beta artifacts as well as current-to-current builds.

Provide check-compatibility with previous and current schema inputs. Combine flatc conformance with RPC route and signature comparison. Report both upgrade directions and explain breaking changes. Support human-readable and JSON compiler and compatibility output with stable diagnostic IDs, severity, messages and source locations when available.

### Reliability and measurement (Q83–Q85)

Use bounded deterministic property tests on pull requests. Schedule longer fuzzing of frames, payloads, errors, nested structures, ID allocation, cancellation and timeout races, connection state and generation. Preserve minimized failures as regression fixtures.

Calibrate endurance workloads on the reference hardware. Start with 100,000 sequential calls, concurrency at configured capacity, 1,000 connections, 1,000 reconnect cycles, 100,000 cancellations and a 30-minute sustained run. Verify resource cleanup, memory bounds and consistent behavior.

Compare equivalent WebSocket workloads for flat-rpc, JSON, raw FlatBuffers, MessagePack and Protocol Buffers. Publish reproducible results including regressions, throughput, p50/p95/p99 latency, serialization and deserialization, memory, payload size, generated code size and browser bundle size.

### Supported environments and consumers (Q86–Q88, Q91)

Test the declared Rust minimum and latest stable, active and maintenance Node LTS lines, latest stable Bun and Deno, a pinned Workers compatibility date, current stable TypeScript and the previous supported major, and current Chromium, Firefox and WebKit. Verify exact ranges against dependencies before advertising them. Automate upgrade testing.

Install packed artifacts in isolated external consumer projects for every role and host without workspace dependency resolution. On each advertised native target, install the CLI via npm without Cargo or an executable override. Verify artifact integrity, flatc resolution, all output languages, output checks, offline reuse and scaffolding. Resolve the current Linux ARM64 flatc provisioning gap before advertising support.

| Trigger | Required evidence |
| --- | --- |
| Pull request | Unit, integration, core interoperability, generation, packaging and bounded property tests |
| Merge to main | Full host and browser matrix |
| Nightly | Fuzzing, endurance, benchmarks and dependency compatibility |
| Release | Complete matrix, native installs, independent upgrades and artifact verification |

### Release integrity and public policy (Q89–Q90, Q92)

Require resumable publication before the next release. Check registry versions and artifact contents, skip verified matches, stop on conflicts, respect rate limits, resume missing packages and verify the complete published set.

Use trusted publishing wherever supported and retire long-lived tokens after successful verification. Provide binary checksums, build provenance, attestations and software bills of materials. Scan dependencies, verify licenses and third-party notices, minimize workflow permissions and pin third-party actions.

Publish the supported wire, generated source, API, schema evolution, compiler and runtime compatibility guarantees. Include deprecation and upgrade procedures. Clearly identify experimental surfaces before 1.0.

## Delivery and documentation

### Release order (Q93–Q94, Q102)

Proceed from 0.1.0-beta.1 directly to incremental 0.2.0 alpha releases, parity qualification in beta and a supported 0.2.0. Preserve the published beta compatibility checks. Keep clean installs, upgrade guidance and release ownership required. The independent pilot and independent upgrades remain 1.0 gates.

Use [G0–G9](../parity-backlog.md) for milestones and explicit issue dependencies. Start tests and examples alongside each feature. Follow the [quality policy](07-quality.md) per ticket. Merge reviewed slices before dependent work. Publication is a separate approved action.

### Documentation (Q95–Q98)

Migrate the static site to VitePress on GitHub Pages. Preserve existing links and visual identity. Keep a working 0.1.0-beta.1 guide, clearly labeled Next content and a version selector. Promote supported 0.2 instructions only after verifying published artifacts. Validate builds, links, runnable examples and tutorials on PRs. Automate deployment from reviewed main changes.

Cover architecture, installation, scaffolding, all four tutorials, authentication, middleware, errors, cancellation, recovery, testing, deployment, schema evolution and the four JavaScript hosts. Include Rust and TypeScript API references, CLI, configuration, wire format, benchmarks, compatibility, migration and changelog.

### Developer experience (Q99–Q101)

Run an in-browser playground with pre-generated examples and an in-memory JavaScript responder. Let readers inspect code, change requests, inspect results and binary frames, compare sizes and trigger errors and timeouts. Defer arbitrary browser schema compilation.

Build Notes Workspace from one schema with a browser app, Rust CLI and interchangeable Rust and JavaScript backends. Demonstrate authenticated multi-user CRUD, search, authorization, error handling, recovery and request inspection. This fixture cannot substitute for an external pilot.

Time an unfamiliar developer from project initialization through a successful call on a supported environment with prerequisites installed. Target five minutes. Record the steps, environment, elapsed time and friction.

### Boundaries (Q103)

Defer symmetric connections, server events, subscriptions, streaming, new languages, HTTP and WebTransport adapters, official Rust WASM support, Workers hibernation, custom serialization, public zero-copy APIs and IDE extensions until after parity qualification.

### Supported release checklist (Q104)

Attach evidence to G9.5. Verify the publication steps again after registry upload before announcing completion.

- [ ] All four language combinations interoperate.
- [ ] Node.js, Bun, Deno and Workers pass host tests.
- [ ] Rust clients exercise secure WebSockets.
- [ ] Published beta consumers pass both upgrade scenarios.
- [ ] Native CLI installs work on all advertised platforms.
- [ ] Scaffolding and watch mode pass end-to-end checks.
- [ ] Schema compatibility checks cover both directions.
- [ ] Security and resource limits pass negative and endurance tests.
- [ ] Reproducible performance measurements are public.
- [ ] All tutorials execute successfully.
- [ ] Versioned public documentation matches released artifacts.
- [ ] Automated publication, recovery and registry verification succeed.
- [ ] Notes Workspace demonstrates interchangeable implementations.
