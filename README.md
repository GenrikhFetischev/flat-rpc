# flat-rpc

Generate a typed TypeScript client and async Rust handlers from FlatBuffers services. Experimental unary RPC. The [notes example](examples/notes/schema.fbs) routes two operations with the same request table by their fully qualified method names.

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

The [test adapter](examples/notes/test.mjs) passes the route as a process argument and the payload over stdin. The [handler](examples/notes/src/main.rs) returns bytes on stdout. Each call starts a process. This demonstrates serialization and routing only. Use trusted responses until response validation is implemented.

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

The generated `createClient` shares one call function and interceptor chain across all services. Methods accept plain objects and optional `signal` and `timeoutMs` settings. Omitted fields keep their schema defaults. Responses are plain objects copied with `structuredClone`. The safe API preserves the original error as `unknown` because a custom transport or interceptor may throw any value. Narrow it with `instanceof RpcError` for RPC details.

The [test listener](examples/notes/examples/websocket.rs) deliberately holds the first Get per connection until Exists completes. The [browser test](examples/notes/browser.mjs) checks reply order, error recovery, local cancellation, disconnect, opt-in recovery after a committed write and isolation from malformed messages. This is a headless integration fixture with a trusted loopback server. Application response verification, host authentication and TLS are outside this example.

## Rust services

Generated Rust bindings require the `flat-rpc-server` crate alongside `flatbuffers`. Implement the generated trait with a borrowed `CallContext` and typed request. Register the handler with `Server::builder().service(rpc::notes_service(&store)).build()`. The [server guide](crates/flat-rpc-server/README.md) covers typed identity, deadlines and standalone routing. The Notes [process adapter](examples/notes/src/main.rs) and [WebSocket listener](examples/notes/examples/websocket.rs) use the same generated service API.

## Resolve flatc

Run `cargo build --locked -p flat-rpc` first. The Notes script runs the same resolver and exports the absolute path for Cargo build scripts.

```sh
target/debug/flat-rpc flatc --flatc /path/to/flatc
target/debug/flat-rpc flatc --cache-dir target/compiler-cache
target/debug/flat-rpc flatc --cache-dir target/compiler-cache --offline
```

The CLI prints the selected path. An explicit `--flatc` overrides `FLATC`. Either must point to a working 26.12.11 executable. Otherwise the resolver searches PATH in order, skipping incompatible versions. Local paths and PATH tools are trusted and run with `--version`.

If no compatible compiler is available, the resolver checks its per-user cache and then uses curl to fetch a [pinned FlatBuffers release](https://github.com/google/flatbuffers/releases/tag/v26.12.11) over HTTPS. Downloads support Linux x86-64, macOS Intel and Apple Silicon, and Windows x86-64. Other hosts need a local compiler. The [manifest](crates/flat-rpc-compiler/src/manifest.rs) pins SHA-256 for the ZIP before extraction and for the executable before every cached use. A mismatch stops resolution. Remove the affected cache entry and rerun online to restore it.

Use a cache directory only you can modify. Defaults are the flat-rpc directory under XDG_CACHE_HOME (or ~/.cache), ~/Library/Caches on macOS, or LOCALAPPDATA on Windows. Set `CARGO_NET_OFFLINE=true` or pass `--offline` to prevent compiler downloads. This setting covers compiler resolution only. Runtime crates never download tools.

## Generate adapters

From examples/notes with the CLI built, run

```sh
flatc -b --schema --bfbs-builtins -o generated schema.fbs
flatc --gen-all --rust --ts --gen-object-api -o generated schema.fbs
../../target/debug/flat-rpc -i generated/schema.bfbs -s server -l rust -o generated/rpc.rs
../../target/debug/flat-rpc -i generated/schema.bfbs -s client -l ts -o generated/rpc.ts
```

Use lowercase namespaces for payload tables. For tables without a namespace, name the entry file schema.fbs. Use --gen-all for included types and --bfbs-builtins to preserve streaming attributes for validation. The generator cannot detect attributes stripped from prebuilt BFBS. Expose the Rust bindings under crate::schema. Direct .fbs input still selects the legacy union protocol. The two paths are wire-incompatible.

See the [research](docs/research.md) and [implementation roadmap](ROADMAP.md).
