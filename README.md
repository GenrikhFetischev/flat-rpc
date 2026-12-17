# flat-rpc

Generate a typed TypeScript client and async Rust handlers from FlatBuffers services. Experimental unary RPC. The [notes example](examples/notes/schema.fbs) routes two operations with the same request table by their fully qualified method names.

## Run the example

Use stable Rust, Node 26.15.1 LTS (see .node-version) with npm, and [flatc 26.12.11](https://github.com/google/flatbuffers/releases/tag/v26.12.11) on PATH. Alternatively set FLATC to the compiler executable. From the repository root run

```sh
sh examples/notes/check.sh
```

The script generates bindings, installs locked example dependencies, runs CLI regression tests, checks strict TypeScript, builds Rust, and exercises binary requests and replies. The [conformance test](examples/notes/conformance.mjs) sends fresh TypeScript frames to a [Rust peer](examples/notes/examples/repack.rs) that decodes and repacks each table. TypeScript checks both wire prefixes byte for byte and compares decoded fields independently of table layout. Expect `Wire v1 conformance passed` at the end.

```ts
const notes = createNotesClient(call);
const note = await notes.get({ key: "hello" });
```

The [test adapter](examples/notes/test.mjs) passes the route as a process argument and the payload over stdin. The [handler](examples/notes/src/main.rs) returns bytes on stdout. Each call starts a process. This demonstrates serialization and routing only. Use trusted responses until response validation is implemented.

## Generate adapters

From examples/notes with the CLI built, run

```sh
flatc -b --schema -o generated schema.fbs
flatc --rust --ts --gen-object-api -o generated schema.fbs
../../target/debug/flat-rpc -i generated/schema.bfbs -s server -l rust -o generated/rpc.rs
../../target/debug/flat-rpc -i generated/schema.bfbs -s client -l ts -o generated/rpc.ts
```

Use schema.fbs, a single lowercase namespace distinct from the filename, and local request and response tables. Expose the Rust bindings under crate::schema. Direct .fbs input still selects the legacy union protocol. The two paths are wire-incompatible.

See the [research](docs/research.md) and [implementation roadmap](ROADMAP.md).
