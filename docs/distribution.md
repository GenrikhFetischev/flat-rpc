# Distribution review

Reviewed 2026-12-17 for [E1](https://github.com/GenrikhFetischev/flat-rpc/issues/28). **Publication remains blocked.** Registry account setup and proof of control are deferred by the maintainer. The Cargo manifests have `publish = false` and the npm workspace and runtime are private.

## Names and responsibility

Genrikh Fetischev is the designated release owner. The intended account is `GenrikhFetischev` on both registries, subject to verification. The [crates.io profile](https://crates.io/users/GenrikhFetischev) resolved. The npm username remains unconfirmed. Verify the signed-in identities and actual package permissions before release. Never put tokens in this repository.

| Registry | Candidates checked | Result |
| --- | --- | --- |
| crates.io | flat-rpc, flat-rpc-cli, flat-rpc-build, flat-rpc-compiler, flat-rpc-core, flat-rpc-server, flat-rpc-websocket | All exact names and underscore equivalents returned HTTP 404 |
| npm | flat-rpc, flatrpc, flat_rpc, flat.rpc | All returned HTTP 404 |

These are public lookup results only. Registry policy, similar names and intervening registrations can still prevent publication. Recheck using the [crates.io API](https://crates.io/api/v1/crates/flat-rpc) and [npm registry](https://registry.npmjs.org/flat-rpc) immediately before release. Review the [Cargo publishing guide](https://doc.rust-lang.org/cargo/reference/publishing.html) and [npm naming guidelines](https://docs.npmjs.com/package-name-guidelines/).

The root Cargo package currently uses `flat-rpc` for the CLI. The [distribution design](specs/06-distribution.md) assigns that name to the application runtime and `flat-rpc-cli` to the CLI. Resolve that split during packaging and retain the `flat-rpc` executable name. No names have been reserved.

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

Local file-list checks found both license texts in all six Cargo packages and the npm runtime. Recheck the final tarballs after packaging changes. No credentials, uploads or registry changes are needed for these local checks.
