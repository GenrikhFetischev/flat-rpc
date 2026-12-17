# 04 · Generated contracts

Keep flatc responsible for payloads. Build one validated service model from BFBS for both targets before writing output. Each method records the original route, resolved request and response tables, and generated names. Sort services and routes for reproducibility. Preserve schema field order.

Generate one TS factory and Rust trait per service. The TS client accepts call options and decodes the expected response. Rust dispatch uses an instance receiver and typed Result. The runtime owns shared errors and connection state. Supply a compatibility adapter for the existing process fixture.

## Acceptance

- [ ] Two services define Get and share NoteKey. Both compile with strict TypeScript and Rust and dispatch to distinct handlers via one connection.
- [ ] Check route length, reserved identifiers, converted-name collisions, streaming metadata and unresolved imports. Reject unsupported cases with a declaration-specific diagnostic before touching output.
- [ ] Cover both matching and distinct schema filename and namespace. Verify included types, nested tables, vectors, optional scalars, and 64-bit values individually. Publish a support table and reject unsupported shapes explicitly.
- [ ] Verify response bounds, offsets, strings and required fields before unpacking supported payloads. Malformed samples must reject with InvalidResponse. Include a structurally compatible wrong-table example to document what verification cannot detect.
- [ ] Reordered declarations preserve route names. Check additive changes with flatc --conform and a separate route and signature comparison. Keep legacy .fbs input isolated.

## Public API commitments

- Generate a unified TypeScript createClient plus individual service factories. All services on a connection share call state. Use plain interfaces that preserve schema defaults, optionality and nullability. The current notes schema permits null strings.
- Strip a trailing Service from TypeScript service names and use lower camel case without pluralizing. Keep Rust trait names identical to schema service names and use snake case for methods. For UserService.GetUserProfile generate client.user.getUserProfile and UserService::get_user_profile. Keep the original route. Detect collisions with generated members such as safe.
- Support flat-rpc generate with an explicit schema and --rust and --ts output paths or an optional flat-rpc.toml with schemas.entry, rust.output and typescript.output. Check flatc compatibility, invoke it for source schemas and retain direct BFBS input for advanced pipelines.
- Share the compiler between the CLI and flat-rpc-build for Cargo build scripts.

## Additional acceptance checks

- [ ] Compile a consumer that uses ordinary nested objects without importing FlatBuffers or calling serialization helpers.
- [ ] Verify explicit CLI paths and equivalent configuration produce identical output. Run --check against stale output and assert nonzero exit with no writes.
- [ ] Compile a build.rs fixture with flat-rpc-build and compare the generated Rust bindings with CLI output.

## Preview schema matrix

These are required capabilities for the preview. Verify each with generated consumers in both languages.

| Feature | Required evidence |
| --- | --- |
| Tables, nested tables, structs, enums and unions | Round trip nested values and each union variant, including the empty case |
| Strings, scalars, defaults, optional scalars and required fields | Distinguish omission, null where permitted, zero, empty and explicit defaults. Reject missing required values |
| Signed and unsigned 64-bit integers | Use TypeScript bigint. Round trip extrema and values beyond safe integer precision |
| Other numeric scalars | Use TypeScript number and test schema range boundaries |
| Vectors | Round trip empty and populated vectors. Map [ubyte] to Uint8Array and Vec<u8> |
| Multiple services, namespaces and includes | Resolve cross-file types and compile colliding short names in distinct namespaces or diagnose naming conflicts |

Defer fixed-length arrays, streaming RPC attributes and custom RPC attributes. Diagnose unsupported constructs before writing output. Include the affected declaration and the unsupported feature.
