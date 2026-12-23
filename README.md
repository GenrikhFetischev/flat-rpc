# flat-rpc

[Documentation](https://genrikhfetischev.github.io/flat-rpc/) · [Rust client and TypeScript server (0.2.0-alpha.3)](https://genrikhfetischev.github.io/flat-rpc/alpha.html) · [TypeScript client and Rust server (0.1 beta)](https://genrikhfetischev.github.io/flat-rpc/tutorial.html)

Generate a typed client and server interface from one FlatBuffers schema. The experimental 0.2 alpha supports Rust and TypeScript in either role. The [notes example](examples/notes/schema.fbs) routes two operations with the same request table by their fully qualified method names.

Start with the [Notes CRUD quickstart](examples/notes/QUICKSTART.md) to run two browser sessions and add a method in a scratch schema.

## Scaffold an Echo app

The [Next tutorials](website/docs/next.md) cover all four Rust and TypeScript pairings. Follow the [JavaScript host guide](website/docs/hosts.md) to run the same service on Node.js, Bun, Deno or local Workers. See [API and operations](website/docs/operations.md) for deployment and migration.

Use a fresh destination in an existing directory. From this checkout on macOS or Linux, install current stable Rust and Node.js 22+ with npm. Run these commands in a POSIX shell.

```sh
cargo build --locked -p flat-rpc-cli
npm ci
npm run build --workspace flat-rpc
export PATH="$PWD/target/debug:$PATH"
flat-rpc init ../echo-demo --local-runtime . --caller typescript --responder rust --transport websocket
cd ../echo-demo
flat-rpc verify
```

Verification generates bindings from `schema.fbs` and `flat-rpc.toml`, installs dependencies, builds the app and prints `hello` after a successful call. WebSocket verification starts a temporary loopback responder on an OS-assigned port. Use this unauthenticated example for local development only.

Omit the caller, responder and transport flags for prompts. Either role can use `rust` or `typescript` (aliases `ts`, `javascript`, `js`). JavaScript examples compile strict TypeScript to Node.js ESM. Choose `websocket` for any pairing or `in-memory` for two roles in one language. Rust-only apps need no npm setup, and TypeScript-only apps need no Cargo after CLI installation.

Keep `--local-runtime .` for development. It records the checkout location in the generated manifests. Omitting it pins registry dependencies to the CLI version for synchronized releases. The 0.1 beta supports a TypeScript caller and Rust responder. Both roles are available in both languages from 0.2.0-alpha.1. The `flat-rpc verify` command requires 0.2.0-alpha.2 or later.

For npm installation without Cargo on the consumer machine, see the [native CLI packaging preview](docs/native-cli.md).

## Run the example

Use stable Rust, Node 26.15.1 LTS (see .node-version) with npm, and either a local flatc 26.12.11 or curl for the first compiler download. From the repository root run

```sh
sh examples/notes/check.sh
```

The script generates bindings, installs locked example dependencies, runs CLI regression tests, checks strict TypeScript, builds Rust, and exercises binary requests and replies. The [conformance test](examples/notes/conformance.mjs) sends fresh TypeScript frames to a [Rust peer](examples/notes/examples/repack.rs) that decodes and repacks each table. TypeScript checks both wire prefixes byte for byte and compares decoded fields independently of table layout. Expect `Wire v1 conformance passed` at the end.

```ts
const notes = createNotesClient(call);
const note = await notes.get({ key: "hello" });
```

The [test adapter](examples/notes/test.mjs) passes the route as a process argument and the payload over stdin. The [handler](examples/notes/src/main.rs) returns bytes on stdout. Each call starts a process. This demonstrates serialization and routing only.

## Run the browser integration

```sh
sh examples/notes/check.sh --browser
```

This runs the fast checks, installs the pinned Chromium headless shell if needed, and launches two isolated clients against a loopback Rust WebSocket listener. Set BROWSER_CHANNEL=chrome to use installed Chrome. The test shuts down both listeners and the browser on completion.

```ts
const connection = await connectWebSocket(url);
const client = createClient(connection.call, [
  next => (route, bytes, options) => {
    console.debug(route);
    return next(route, bytes, options);
  },
]);
try {
  const key = { key: "hello" };
  const [note, status] = await Promise.all([
    client.notes.get(key, { timeoutMs: 2000 }),
    client.safe.notes.exists(key),
  ]);
  if (status.ok) console.log(note.text, status.value.exists);
  else console.error(status.error);
} finally {
  connection.close();
}
```

The generated `createClient` shares one call function and interceptor chain across all services. Methods accept plain objects and optional `signal` and `timeoutMs` settings. Omitted fields keep their schema defaults. Generated readers return plain objects and copy byte vectors into independent arrays. The safe API preserves the original error as `unknown` because a custom transport or interceptor may throw any value. Narrow it with `instanceof RpcError` for RPC details.

The [test listener](examples/notes/examples/websocket.rs) deliberately holds the first Get per connection until Exists completes. The [browser test](examples/notes/browser.mjs) checks reply order, error recovery, local cancellation, disconnect, opt-in recovery after a committed write and isolation from malformed messages. This is a headless integration fixture with a trusted loopback server. Fixed demo cookies simulate writer and reader sessions. The host must provide real authentication and TLS.

## Measure browser performance

After the browser integration, run `sh examples/notes/perf/check.sh`. The [performance report](examples/notes/perf/README.md) includes the seeded 10,000-call workload, comparison with JSON and raw FlatBuffers, and measurement limits. To inspect live client state, read `connection.pendingCount` on a connection returned by `createConnection` before shutdown.

## Scalar and byte mappings

The [scalar schema](tests/integration/scalars/schema.fbs) runs through a [generated TypeScript client](examples/notes/scalars.mjs) and [Rust echo handler](examples/notes/examples/scalars.rs) in the Notes checks.

| FlatBuffers | TypeScript | Rust |
| --- | --- | --- |
| `long`, `ulong` | `bigint` | `i64`, `u64` |
| 8-, 16- and 32-bit integers | `number` | Matching signed or unsigned integer |
| `float`, `double` | `number` | `f32`, `f64` |
| `bool` | `boolean` | `bool` |
| Required string | `string` | `String` |
| Required `[ubyte]` | `Uint8Array` | `Vec<u8>` |
| Nullable strings, byte vectors and optional scalars | Value or `null` | `Option<T>` |

Omitting a scalar uses the schema default. An omitted nullable field reads back as `null`. Empty strings and empty byte arrays remain distinct from null. The generated client rejects missing required fields and wrong input types with `TypeError` before sending. Fractional integers, integer overflow and non-finite floating point values reject with `RangeError`. Float values round to single precision on the wire.

## Compound payloads

The [Drawing fixture](tests/integration/scalars/schema.fbs) exercises the following mappings through generated TypeScript and Rust bindings.

| FlatBuffers | TypeScript client |
| --- | --- |
| Nested table | Plain object, or `null` for an absent optional table |
| Struct | Object with every member required, including nested structs |
| Ordinary enum | Numeric value declared by the schema. Unknown outgoing values fail before transmission |
| Union of tables | Tagged object with `type` and `value`, or `null` for an empty optional union |
| Vectors of scalars, enums, strings, structs or tables | Arrays in wire order. Optional vectors distinguish `null` from `[]`. Byte vectors use `Uint8Array` |

```ts
const drawing = await client.echo.draw({
  shape: { type: "Dot", value: { point: { x: 7, y: -3 } } },
  tags: ["first", "second"],
});
if (drawing.shape?.type === "Dot") console.log(drawing.shape.value.point);
```

The current RPC subset excludes fixed-length arrays, bit flags, 64-bit enums, vectors of unions, non-table union variants, streaming and custom RPC attributes. The compiler checks these before publishing bindings when the schema metadata is available.

### Incoming payloads

Generated TypeScript bindings import `flat-rpc/verify` alongside `flatbuffers`. Build the local runtime with `npm ci && npm test` at the repository root. The [Notes example](examples/notes/check.sh) links and builds the workspace package automatically.

Rust rejects malformed requests with `InvalidRequest` before calling the handler. TypeScript rejects malformed success payloads with `InvalidResponse` before unpacking. Other calls on the connection can continue. Both peers check offsets, lengths, required fields, UTF-8 and union tags. They limit traversal to 64 nested records, 65,536 record visits, 1,048,576 field visits, 262,144 non-byte vector elements and 8 MiB of cumulative spans. Repeated references count each time they are read.

Verification checks structure. For example, an empty Drawing can decode as a NoteStatus with its default boolean. Applications must validate domain rules and opaque error details separately. The [verification corpus](examples/notes/verification.mjs) exercises malformed payloads, limits and reproducible mutations.

## Rust callers

Use `--rust generated --rust-role client` or `flat_rpc_build::configure().role(flat_rpc_build::Role::Client)`. Add `flatbuffers` and the `flat-rpc` facade with `default-features = false, features = ["client"]` for a caller without the server runtime. Explicit roles use `::flat_rpc`. For a dependency renamed to `rpc`, use `--rust-runtime-path rpc`, `runtime_path = "rpc"` under `[rust]`, or `.runtime_path("rpc")` in the build script. Omitting both role and runtime path retains the original `::flat_rpc_server` paths.

```rust
let client = Client::new(connection.clone());
let note = client.notes().get(&key).timeout(Duration::from_secs(3)).await?;
let status = NotesClient::new(connection.clone()).exists(key).await?;
```

With `--rust-role both`, `rpc.rs` includes `rpc-client.rs` and `rpc-server.rs` alongside one set of payload bindings. Enable `in-memory` for both roles and run `flat_rpc::in_memory::serve(driver, &server)` concurrently with calls. The [consumer fixture](crates/flat-rpc-build/tests/fixtures/consumer.rs) demonstrates setup and shutdown.

## Rust services

Legacy Rust bindings require the `flat-rpc-server` crate alongside `flatbuffers`. Implement the generated trait with a borrowed `CallContext` and typed request. Register the handler with `Server::builder().service(rpc::notes_service(&store)).build()`. The [server guide](crates/flat-rpc-server/README.md) covers typed identity, deadlines and standalone routing. The Notes [process adapter](examples/notes/src/main.rs) and [WebSocket listener](examples/notes/examples/websocket.rs) use the same generated service API.

## Observe calls

Both runtimes leave instrumentation off by default. Neither installs an exporter, opens a telemetry connection or requires a collector. Events omit routes, payloads, error messages and details. Call IDs are local to a connection and can repeat after reconnect.

Pass `onCallEvent` to `createConnection` or `connectWebSocket` to observe TypeScript calls.

```ts
const connection = createConnection(transport, {
  onCallEvent(event) {
    if (event.phase === "error") countFailure(event.code)
  },
})
```

Each admitted call produces a `request` and one `response` or `error` with the same `id`. Notifications run in microtasks. Observer failures are ignored. Calls rejected before ID allocation emit nothing. A response means the connection accepted a success frame. Generated payload verification runs downstream and can still fail.

Enable the `tracing` Cargo feature on `flat-rpc-server` and configure an application subscriber at INFO. Each accepted request creates a `flat_rpc.call` span with its ID. The span receives a `request` event followed by `response` when a success reply is queued, or `error` on failure, overload or cancellation. Delivery to the peer is a separate transport operation.

### OpenTelemetry assessment

Applications can connect the Rust spans to an existing SDK with [tracing-opentelemetry](https://docs.rs/tracing-opentelemetry/latest/tracing_opentelemetry/) and map client events to [local spans](https://opentelemetry.io/docs/specs/otel/trace/api/). Keep sampling, export and redaction in the host. Wire v1 carries no trace context, so automatic cross-peer parentage would require a protocol change. Avoid using connection-local IDs as trace IDs or metric labels. The test suite checks local events only.

## Resolve flatc

Run `cargo build --locked -p flat-rpc-cli` first. The Notes script runs the same resolver and exports the absolute path for Cargo build scripts.

```sh
target/debug/flat-rpc flatc --flatc /path/to/flatc
target/debug/flat-rpc flatc --cache-dir target/compiler-cache
target/debug/flat-rpc flatc --cache-dir target/compiler-cache --offline
```

The CLI prints the selected path. An explicit `--flatc` overrides `FLATC`. Either must point to a working 26.12.11 executable. Otherwise the resolver searches PATH in order, skipping incompatible versions. Local paths and PATH tools are trusted and run with `--version`.

If no compatible compiler is available, the resolver checks its per-user cache and then uses curl to fetch a [pinned FlatBuffers release](https://github.com/google/flatbuffers/releases/tag/v26.12.11) over HTTPS. Downloads support Linux x86-64, macOS Intel and Apple Silicon, and Windows x86-64. Other hosts need a local compiler. The [manifest](crates/flat-rpc-compiler/src/manifest.rs) pins SHA-256 for the ZIP before extraction and for the executable before every cached use. A mismatch stops resolution. Remove the affected cache entry and rerun online to restore it.

Use a cache directory only you can modify. Defaults are the flat-rpc directory under XDG_CACHE_HOME (or ~/.cache), ~/Library/Caches on macOS, or LOCALAPPDATA on Windows. Set `CARGO_NET_OFFLINE=true` or pass `--offline` to prevent compiler downloads. This setting covers compiler resolution only. Runtime crates never download tools.

## Generate bindings

Build the CLI with `cargo build --locked -p flat-rpc-cli`. From the repository root, generate the Notes payloads and RPC adapters, then verify the same files using the [example configuration](examples/notes/flat-rpc.toml).

```sh
target/debug/flat-rpc generate examples/notes/schema.fbs \
  --rust examples/notes/generated/rpc.rs \
  --ts examples/notes/generated/rpc.ts
target/debug/flat-rpc generate --config examples/notes/flat-rpc.toml --rust-role server --ts-role client --check
```

Select one or both targets. An extensionless output is a directory and defaults to `rpc.rs` or `rpc.ts`. If flatc already generates `rpc.ts`, directory output uses `rpc-client.ts` for the adapter. Payload bindings go beside the adapter. Use a dedicated output directory. With no schema argument, `generate` reads `flat-rpc.toml` in the current directory. Paths inside the file resolve relative to the file.

```toml
[schemas]
entry = "schema.fbs"
[rust]
role = "server"
output = "generated/rpc.rs"
[typescript]
role = "client"
output = "generated/rpc.ts"
```

CLI role and output options override individual configuration fields. CLI paths resolve from the working directory. Roles accept `client`, `server` or `both`. Rust defaults to server. TypeScript and JavaScript default to client. All three languages support all three roles.

For TypeScript, `--ts generated --ts-role server` emits `generated/rpc.ts` with a `NotesService` descriptor and a `NotesHandler<State>` interface for the Notes example. Objects and classes can implement handlers with a plain request and optional-to-use call context. Return a plain response or a promise. Blocking synchronous work stalls the event loop. Use `--ts-role both` to exercise a generated caller and responder together.

```ts
import { createClient, NotesService } from "./generated/rpc.js";
import { createServer, ApplicationError } from "flat-rpc/server";
import { connectInMemory } from "flat-rpc/testing";

const server = createServer<{ user: string }>().register(NotesService, {
  get({ key }, ctx) {
    if (!key) throw new ApplicationError(1001, "Missing key");
    return { key, text: ctx.state.user };
  },
  exists({ key }) { return { exists: !!key }; },
});
const connection = connectInMemory(server, () => ({ user: "Ada" }));
const client = createClient(connection.call);
await client.notes.get({ key: "welcome" });
connection.close();
```

The state factory runs once per call and can capture authenticated connection data. Register middleware with `server.use(layer)` or pass `{ middleware: [layer], methods: { get: { middleware: [otherLayer] } } }` as the third registration argument. Each async layer receives `(ctx, next)`. Use `await next()` once to continue or throw an application error to reject the call. Server layers wrap service layers, which wrap method layers. Request verification runs before the handler.

For an asynchronous connection hook, await `connection.ready` before calling methods. The in-memory responder exposes the handler deadline through `ctx.deadline` and aborts `ctx.signal` on timeout or disconnect. Caller cancellation only stops the caller from waiting.

With `--ts-role both`, import from `rpc-client.js` or `rpc-server.js` to load a single role. They share `rpc-contracts.ts` and the payload bindings. The `rpc.ts` entry point re-exports both roles.

During development, keep bindings up to date as you edit the entry schema or any transitive include.

```sh
cargo run -p flat-rpc-cli -- generate examples/notes/schema.fbs --ts target/watch --watch
```

The watcher waits for edits to settle and retries after schema errors, including missing includes. It preserves the last valid bindings and skips unchanged files. Use `--format json` for newline-delimited reports. Restart after changing configuration. Stop with Ctrl+C.

For committed bindings, run `generate --check` in CI. It uses a local or cached compiler, stages expected bindings in temporary storage and exits nonzero with the missing or changed paths. It leaves output files and the compiler cache untouched. Commit the hidden `.flat-rpc-<adapter>.json` alongside each adapter to check obsolete paths too. For older trees run generation once to create missing manifests before enabling the check.

Generation records the compiler version and SHA-256 hashes of schema inputs and outputs. Regenerating the same adapter removes obsolete files only when their hashes still match. A differing untracked file or a manual edit stops publication. Move your changes aside before retrying. Keep output directories free of symlinks. Populate a cold cache first with `flat-rpc flatc`. Both commands accept `--flatc`, `--cache-dir` and `--offline`.

### JavaScript modules

Use `--js generated --js-role both` or set `output = "generated"` and `role = "both"` under `[javascript]`. The CLI generates ES2022 modules and matching `.d.ts` files for the payloads and adapters. You can also specify an entry file such as `--js generated/bindings.js`. Use a separate directory for `--ts` if you also want the TypeScript sources.

Run this example from the checkout with Node.js, tar and curl available. Consumers need only the runtime and FlatBuffers in an ESM project (`"type": "module"`).

```sh
npm ci --ignore-scripts
npm run build --workspace flat-rpc
cargo run -p flat-rpc-cli -- generate examples/notes/schema.fbs --js generated --js-role both
node --input-type=module <<'JS'
import { NotesService, createClient } from "./generated/rpc.js";
import { createServer } from "flat-rpc/server";
import { connectInMemory } from "flat-rpc/testing";

const connection = connectInMemory(createServer().register(NotesService, {
  get({ key }) { return { text: key }; },
  exists() { return { exists: true }; }
}));
console.log(await createClient(connection.call).notes.get({ key: "welcome" }));
connection.close();
JS
```

On first use, `--js` downloads the TypeScript 5.9.3 npm archive to the compiler cache. This release has a portable JavaScript compiler that runs on Node.js across platforms. The workspace uses TypeScript 7 to check the emitted declarations independently. The generator verifies SHA-256 on every use and unpacks the archive in temporary storage. Run JavaScript generation once online before using `--offline` or `--check` with that cache. Neither generation nor execution requires a project TypeScript installation or tsconfig.

### Cargo build scripts

Add `flat-rpc-build` as a build dependency as in the [Notes manifest](examples/notes/Cargo.toml). The [build script](examples/notes/build.rs) tracks included schemas and generates Rust into Cargo’s OUT_DIR. The [process example](examples/notes/src/main.rs) compiles those outputs directly.

```rust
// build.rs
fn main() {
    // Explicit roles use the flat-rpc facade.
    flat_rpc_build::configure()
        .role(flat_rpc_build::Role::Server)
        .generate("schema.fbs")
        .expect("generate RPC bindings");
}
```

```rust
// src/main.rs
mod schema { include!(concat!(env!("OUT_DIR"), "/schema_generated.rs")); }
mod rpc { include!(concat!(env!("OUT_DIR"), "/rpc.rs")); }
```

The payload filename follows the schema stem. Keep Rust payload bindings under `crate::schema`. Use lowercase namespaces and name the entry file `schema.fbs` for tables without a namespace.

### Precompiled schemas

For an existing payload pipeline, `flat-rpc generate schema.bfbs --rust generated/rpc.rs --ts generated/rpc.ts` emits only the adapters and skips compiler discovery. Produce the BFBS with `flatc -b --schema --bfbs-builtins` so streaming attributes survive validation. Generate companion payloads with `--gen-all --gen-object-api`. With `--js`, the generator invokes flatc even for BFBS input to include the JavaScript payloads and declarations.

### Migrate from the handwritten compiler

**Wire v1 is incompatible with the old root-union protocol.** A new client and an old server cannot share a session. If you already used the old flags with a BFBS file, you were using the reflection compiler. Change the command and verify your generated bindings.

1. Keep the payload tables. Declare operations in `rpc_service` as in [Notes](examples/notes/schema.fbs). Give each operation a stable namespace, service and method name. Both `notes.Notes.Get` and `notes.Notes.Exists` accept `NoteKey`. The route selects the handler. Remove the old envelope and its union if nothing else consumes them. Ordinary payload unions are still supported.
2. Replace `-i`, `-o`, `-s` and `-l` with the commands below. Generate into fresh directories to avoid importing stale files. Source input generates payloads and adapters. For precompiled input use the adapter-only command above.
3. Implement the generated Rust trait and register its service. Bind the generated TypeScript client to the connection's call function. Remove manual union wrapping, request correlation and reply dispatch. See the [browser quickstart](examples/notes/QUICKSTART.md) and [Wire v1 reference](docs/specs/01-wire.md).
4. Exercise both ends together. For a staged rollout, keep a separate legacy endpoint until old clients drain. Roll back both peers together if needed. There is no protocol negotiation or bridge.

```sh
cargo build --locked -p flat-rpc-cli
target/debug/flat-rpc generate examples/notes/schema.fbs --rust target/migration/rust --ts target/migration/ts
target/debug/flat-rpc generate examples/notes/schema.fbs --rust target/migration/rust --ts target/migration/ts --check
sh examples/notes/check.sh --browser
```

The [last revision with the handwritten compiler](https://github.com/GenrikhFetischev/flat-rpc/tree/6abf003c1ff0fee3a66850aafe20ca35debb5a4e) is available for recovery. From a clone containing that commit, extract it separately with `git archive --format=zip -o target/legacy-source.zip 6abf003c1ff0fee3a66850aafe20ca35debb5a4e` after creating the target directory. Keep your original schemas and deployed artifacts for rollback.

See the [research](docs/research.md) and [implementation roadmap](ROADMAP.md).

## Check schema compatibility

```sh
work=$(mktemp -d)
echo 'table A {} rpc_service Echo { Ping(A):A; }' > "$work/released.fbs"
echo 'table A { child:Child; } table Child { name:string (required); } rpc_service Echo { Ping(A):A; }' > "$work/proposed.fbs"
cargo run -p flat-rpc-cli -- check-compatibility --previous "$work/released.fbs" --current "$work/proposed.fbs" --format json
```

The check runs flatc conformance from the released schema to the proposed schema. Optional field additions pass. A conformance failure conservatively flags both directions. Each caller also needs a matching route and fully qualified request and response types on the opposite responder. A new method breaks calls to older responders until they upgrade. Removing a method breaks older callers. Required fields are checked in the direction each request and response travels. Either incompatibility exits with status 1.

Pass `--format json` (or `--json`) to `generate` or `check-compatibility` for one JSON object on stdout. Read `success` and inspect `diagnostics` for compiler failures. Completed comparisons report `compatible` and `diagnostics` under `previous_to_current` and `current_to_previous` (caller to responder). Each error has `id`, `severity` and `message`, plus `file`, `line` and `column` when flatc provides a position. Match on `compiler.error`, `flatc.schema`, `flatc.conformance`, `rpc.missing_route`, `rpc.required_field` or `rpc.signature_changed`. Message wording can change.

## Packaging and releases

The [release guide](docs/publishing.md) covers local installation from archives, the support matrix and publishing through a GitHub Release. The Rust runtime is `flat-rpc` with optional `websocket` and `tracing` features. The `flat-rpc-cli` crate installs the executable used by the npm launcher.

## License

First-party code is available under either the [MIT License](LICENSE-MIT) or [Apache License 2.0](LICENSE-APACHE), at your option. See the [distribution review](docs/distribution.md) for third-party notices and release prerequisites.
