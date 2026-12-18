# Distribution review

Reviewed 2026-12-18 for [G0.2](https://github.com/GenrikhFetischev/flat-rpc/issues/61). The [beta](https://github.com/GenrikhFetischev/flat-rpc/releases/tag/v0.1.0-beta.1) is experimental. The [release workflow run](https://github.com/GenrikhFetischev/flat-rpc/actions/runs/50281517086) failed. Independent registry checks found all eight packages at `0.1.0-beta.1`.

## Names and responsibility

Genrikh Fetischev is the designated release owner. Verify publisher permissions and [release approval](publishing.md) before uploading. Public reads cannot establish publishing rights.

| Registry | Published packages | Archive evidence |
| --- | --- | --- |
| [crates.io](https://crates.io/crates/flat-rpc/0.1.0-beta.1) | flat-rpc, flat-rpc-cli, flat-rpc-build, flat-rpc-compiler, flat-rpc-core, flat-rpc-server, flat-rpc-websocket | All seven archives record the [tag commit](https://github.com/GenrikhFetischev/flat-rpc/commit/8232c7a7b9c1a84101ce498d5230269c52958a8b) in `.cargo_vcs_info.json`. The CLI installs the `flat-rpc` executable. |
| [npm](https://registry.npmjs.org/flat-rpc/0.1.0-beta.1) | flat-rpc | The tarball includes JavaScript caller, WebSocket, wire and verification modules, declarations and a CLI shim. Both `latest` and `next` resolved to the beta. Pin the version for reproducible installs. |

## Legacy gates

- [Preview #18](https://github.com/GenrikhFetischev/flat-rpc/issues/18) remains open with all seven children closed. The beta ships the shared compiler, TypeScript caller and Rust responder. The [Notes checks](../examples/notes/check.sh) exercise schema mappings, validation, generation and CRUD. Observability tests and [performance measurements](../examples/notes/perf/README.md) supplement those fixtures. Publication alone cannot establish every [preview gate](specs/07-quality.md#preview-gates), including complete malformed-input coverage and performance budgets.
- [Supported release #27](https://github.com/GenrikhFetischev/flat-rpc/issues/27) remains open with #28 and #29 closed. Both license files ship in every archive. The [installation rehearsal](../scripts/rehearse.sh) installs local archives and keeps a client across an additive schema change. Independent upgrades between published versions remain unverified. No stable 0.1.0 was found. The [release train](specs/07-quality.md#release-train) targets 0.2.0 for support.

## License and notice review

The maintainer authorized [MIT](../LICENSE-MIT) or [Apache-2.0](../LICENSE-APACHE) for first-party code. The copyright range starts with the first repository commit in 2022. Both texts are copied into each package so standalone archives include them. Update the package copies together with the root files.

From the repository root with Node 26 and Cargo installed, run

```sh
node --test scripts/*.test.mjs
node scripts/notices.mjs
```

The second command reads locked Cargo metadata and writes a review bundle to `target/rust-notices.txt`. It includes 114 external packages from the root workspace lockfile, including target-specific, development and build dependencies. It collects top-level license, copying, authors and notice files. Review each shipped artifact's actual dependencies, nested notices and source headers before distributing binaries. The bundle is an inventory and does not establish clearance.

- The scan includes `cfg_aliases` 0.2.2's NOTICES.md for tectonic_cfg_support and `unicode-ident` 1.0.27's additional Unicode license. Preserve applicable upstream notices.
- Four archives lacked a top-level LICENSE or COPYING file. FlatBuffers [25.12.19](https://github.com/google/flatbuffers/blob/7e163021e59cca4f8e1e35a7c828b5c6b7915953/LICENSE) and [26.12.11](https://github.com/google/flatbuffers/blob/2dd7856f43061de02fae4f41470149fe108dd1b8/LICENSE) have the same Apache-2.0 text as the locked FlatBuffers npm dependency. The [r-efi 7.2.0 AUTHORS file](https://github.com/r-efi/r-efi/blob/c0371abfefa6e779867c378f62f750747e320ca9/AUTHORS) contains licensing terms and is included in the scan.
- [flatbuffers-reflection 0.1.0](https://docs.rs/crate/flatbuffers-reflection/0.1.0/source/src/lib.rs) declares Apache-2.0 and carries Google copyright and license headers. Its recorded Git revision `f9ea75f37eecf1eac87ddd709908354f33a0e92b` returned 404 upstream. Use the locked crate source for attribution and reconcile provenance before shipping a bundled compiler.
- The npm runtime currently has no production dependencies. Generated clients import FlatBuffers separately. The examples, test tools and downloaded flatc binaries are outside this Cargo inventory. Review their licenses separately if bundling them. Keep third-party terms distinct from the project license.

Recheck the final tarballs after packaging changes. No credentials, uploads or registry changes are needed for these local checks.

## Packed JavaScript runtime

Install `flat-rpc` with `flatbuffers` 25.2.10 or 25.9.23. Only consumers of
`flat-rpc/node` need the optional `ws` peer (^8.23.3).

With Node.js, Bun and Deno on PATH, run the following from the repository root.

```sh
npm ci --ignore-scripts
npm ci --ignore-scripts --prefix packages/flat-rpc/test/workers
packages/flat-rpc/test/workers/node_modules/.bin/playwright install --only-shell chromium
npm run test:packed -w flat-rpc
```

For each supported peer version the check installs the tarball in a fresh
temporary project. Bun, Deno, Workers (Miniflare) and Chromium run before
installing `ws` for Node. Chromium imports the browser bundle with the
WebSocket global removed. Each host exercises the caller and responder
through `flat-rpc/testing` and decodes a framework error.
