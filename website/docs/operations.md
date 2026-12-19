---
title: API and operations
---

Next covers the experimental 0.2 line. Start with [a working Echo app](./next.md). A schema defines the service and its methods. The compiler uses flatc to generate payload types and RPC bindings. A caller sends a unary request through a transport adapter. The responder selects a handler by route and returns one reply.

## CLI and configuration

Run these commands inside a verified Echo app. The first command shows the compiler path. The second checks for stale bindings without writing files or downloading a compiler.

```Check generated files
flat-rpc flatc
flat-rpc generate --check
```

- **init** creates a fresh directory. Pick a caller, responder and transport interactively or supply flags. Use `--local-runtime` with a built checkout for Next.
- **verify** builds and runs a scaffold. Use `flat-rpc verify --json` for a machine-readable result on stdout. Build logs and the caller's output go to stderr in this mode.
- **generate** reads `flat-rpc.toml` by default. Use `--config` for another file or pass a schema and explicit outputs. Use `--watch` during edits. Commit the generated files and their hidden manifests together if you check bindings into source control.
- **flatc** resolves the schema compiler. Use `--offline` after warming the cache, or supply an executable with `--flatc`.
- **check-compatibility** compares both caller-to-responder upgrade directions. See the migration procedure below.

For a TypeScript caller and Rust responder, the scaffold writes this configuration. Paths in the file are relative to its directory.

```flat-rpc.toml
[schemas]
entry = "schema.fbs"
[rust]
output = "src/bindings"
role = "server"
[typescript]
output = "bindings"
role = "client"
```

Use `both` to generate both roles for one language. Each connection still has one caller and one responder. Use `[javascript]` for ESM and declarations. CLI overrides include `--rust-role`, `--ts-role` and `--js-role`. Give each language a separate output directory.

## Rust API

- **Caller** — connect with `flat_rpc::websocket::Client::new().connect(&url).await`. Construct `EchoClient::new(connection.clone())` and await `client.say(message)`. Set a deadline with `.timeout(duration)` before awaiting. Clones share pending calls and IDs. Drop a call to stop waiting locally. Close the connection with `connection.close().await`.
- **Responder** — implement the generated `Echo` trait. Its `say` method receives `&CallContext` and a `MessageT` and returns `Result<MessageT, RpcError>`. Register `echo_service(&handler)` with `Server::builder().service(...).build()`. Keep the handler alive while serving. Pass the server and connection extensions to `accept_server`.
- **Middleware** — authenticate at the host and put the verified identity in connection extensions. Use `.layer(...)` for short synchronous checks. Read `ctx.route()`, `ctx.deadline()` and per-call extensions in handlers. Limit access to records owned by that identity.

See the [caller](https://github.com/GenrikhFetischev/flat-rpc/blob/main/crates/flat-rpc-client/README.md), [dispatch](https://github.com/GenrikhFetischev/flat-rpc/blob/main/crates/flat-rpc-server/README.md) and [WebSocket](https://github.com/GenrikhFetischev/flat-rpc/blob/main/crates/flat-rpc-websocket/README.md) references for limits, hooks and recovery.

## TypeScript API

- **Caller** — await `connectWebSocket(url)` from `flat-rpc/websocket`. Pass `connection.call` to the generated `createClient`. Call `client.echo.say({ text: "hello" })` and close the connection in a `finally` block. The underlying call accepts `signal` and `timeoutMs`.
- **Responder** — import `createServer` from `flat-rpc/server` and call `server.register(EchoService, handlers)`. A handler receives the decoded request and a context. Return a plain object or a promise. Pass `context.signal` to cancellable work.
- **Middleware** — register `server.use(async (context, next) => { ... })` before registering services. Check authorization using verified connection state and `context.route`. Await `next()` once to continue. Throw `ApplicationError` for an expected denial.

The [runtime reference](https://github.com/GenrikhFetischev/flat-rpc/blob/main/packages/flat-rpc/README.md) describes options for each [JavaScript host](./hosts.md).

## Errors and recovery

Application error codes range from 1000 to 65535. Send only messages safe for the caller. Reserve 1 through 999 for framework errors. A malformed payload can fail one call, while a framing violation can close the connection.

After a timeout, local cancellation or disconnect, a submitted write may already have committed. Check the stored result before repeating it. For example, read the note by key before retrying a create. JavaScript exposes `RpcError.outcomeUnknown` for uncertain outcomes.

Reconnection is opt-in. Set `reconnect.maxAttempts` and observe `onStateChange` in JavaScript. In Rust, provide fresh credentials for each handshake. Calls made during backoff fail immediately. A replacement socket starts with fresh IDs and never replays requests.

## Test and deploy

Use `flat-rpc/testing` with `connectInMemory` or Rust’s `in-memory` feature for handler tests. Then exercise the real adapter with allowed and denied identities, a slow handler, a dropped socket and a fresh connection. The [Notes Workspace](https://github.com/GenrikhFetischev/flat-rpc/blob/main/examples/notes/workspace/README.md) demonstrates the same operations against two backends.

Terminate TLS at the host or proxy, forward WebSocket upgrades and allow only trusted browser origins. Authenticate before serving requests. Set transport size limits alongside RPC limits, cap concurrency and monitor rejected calls, queued bytes and timeouts. Avoid logging tokens and payloads. Stop accepting upgrades before draining active calls during shutdown. For JavaScript, await `server.shutdown(graceMs)`.

## Wire and compatibility

Wire v1 carries one frame per binary WebSocket message. The eight-byte header holds version, kind, route length and call ID. The request route `demo.Echo.Say` is padded to align its FlatBuffer. Replies use the same call ID and omit the route. The default 1 MiB limit includes all framing. Inspect frames in the [playground](./playground.md) or read the [wire layout](https://github.com/GenrikhFetischev/flat-rpc/blob/main/docs/specs/01-wire.md).

CI checks the locked Rust workspace on Linux with 1.89.0 and stable, Node.js 22, 24 and 26, and TypeScript 6.0.3 and 7.1.2. The Echo scaffold pins TypeScript 7.0.2. The schema compiler is flatc 26.12.11. See the [tested combinations](https://github.com/GenrikhFetischev/flat-rpc/blob/main/docs/interop.md) and [benchmark methodology and results](https://github.com/GenrikhFetischev/flat-rpc/blob/main/benchmarks/README.md). These are development checks. Generated source and runtime APIs may change during the preview.

## Changes since 0.1.0-beta.1

Next adds Rust callers, JavaScript responders, explicit generation roles, watch mode, compatibility reports and the Echo scaffold. Use `flat-rpc verify` for scaffold verification. The [beta tutorial](./tutorial.md) uses the published toolchain.

## Upgrade and deprecate a method

1. Save the deployed schema as `released.fbs`. Pin matching CLI and runtime versions in a separate build. Keep the previous binaries and schema for rollback.
2. Preserve field IDs, types, defaults and requiredness. Append optional fields. To replace a method, add its successor alongside the old route and keep both handlers during migration.
3. Run the comparison below. Inspect `previous_to_current` for old callers and `current_to_previous` for new callers. A newly added route can fail against old responders. Deploy responders that understand it before enabling new calls.

```Compare the deployed and edited schemas
flat-rpc check-compatibility --previous released.fbs --current schema.fbs --format json
```

4. Regenerate and compile both sides. For legacy Rust code, omitting the role and runtime path retains `::flat_rpc_server` paths. Explicit roles use `::flat_rpc` by default. Configure `runtime_path` for a renamed Rust dependency.
5. Exercise old and new peers together. Announce the replacement and removal plan to consumers, migrate callers and monitor old-route traffic. Retire a route only after consumers and rollback versions have moved on. Treat removal as a breaking change.
