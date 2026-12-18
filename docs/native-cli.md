# Native CLI packages for npm

The standalone launcher is under test. The published `flat-rpc@0.2.0-alpha.1` runtime still uses its existing shim. This change does not publish the launcher or platform packages.

## Try a local build

Use the repository Node version, npm, stable Rust and curl on a build machine. From the repository root on macOS or Linux x64 run

```sh
cargo build --release --locked -p flat-rpc-cli
node scripts/check-native.mjs "$(node -p "process.platform + '-' + process.arch")"
```

On Windows x64 use the same Cargo command and `node scripts/check-native.mjs win32-x64`. On Linux ARM64 first build the pinned compiler as described below.

The check stages two archives in a fresh `target/native-*` directory. It installs them into a temporary project and generates TypeScript bindings with no Rust tools on the search path. To try the command yourself, copy both tarballs to an empty npm project. In a POSIX shell run

```sh
npm install --offline --ignore-scripts ./*.tgz
./node_modules/.bin/flat-rpc-cli flatc --offline
./node_modules/.bin/flat-rpc-cli generate schema.fbs --ts generated
```

Supply your own `schema.fbs` for generation. The local fixture contains just the build host. Never publish a fixture.

## How resolution works

The `@genrikh/flat-rpc-cli` package exposes `flat-rpc-cli`. The runtime and Cargo keep their existing `flat-rpc` commands. Each launcher pins optional dependencies to its own exact version. npm selects by operating system and CPU. Keep optional dependencies enabled.

| Node target | Optional package |
| --- | --- |
| macOS Apple silicon | `@genrikh/flat-rpc-cli-darwin-arm64` |
| macOS Intel | `@genrikh/flat-rpc-cli-darwin-x64` |
| Linux ARM64 | `@genrikh/flat-rpc-cli-linux-arm64` |
| Linux x64 | `@genrikh/flat-rpc-cli-linux-x64` |
| Windows x64 | `@genrikh/flat-rpc-cli-win32-x64` |

Linux builds target glibc on Ubuntu 24.04. Each platform archive carries the Rust CLI and flatc. The launcher checks each bundled executable against SHA-256 digests in the launcher before use. If validation fails, reinstall from a trusted source. The hashes detect damaged or mismatched platform packages. They assume the launcher itself is trusted.

Set `FLAT_RPC_CLI` to use your own executable and its compiler resolution. Set `FLATC` to select an external compiler. Overrides are trusted local paths. The Rust CLI checks the compiler version.

## Build provenance

For four targets the [check script](../scripts/check-native.mjs) starts with a fresh cache. The Rust resolver verifies the upstream ZIP and extracted flatc against the [pinned hashes](../crates/flat-rpc-compiler/src/manifest.rs). The [26.12.11 release](https://github.com/google/flatbuffers/releases/tag/v26.12.11) lacks a Linux ARM64 binary. On that host use the same source revision and build settings as the [CI matrix](../.github/workflows/check.yml).

```sh
git clone --no-checkout https://github.com/google/flatbuffers.git target/flatbuffers
git -C target/flatbuffers checkout --detach 2dd7856f43061de02fae4f41470149fe108dd1b8
cmake -S target/flatbuffers -B target/flatbuffers-build -DCMAKE_BUILD_TYPE=Release -DFLATBUFFERS_BUILD_TESTS=OFF
cmake --build target/flatbuffers-build --target flatc --parallel 3
```

For a complete launcher collect the five platform tarballs and their corresponding target JSON files from the same version into one directory and run `node scripts/native-pack.mjs launcher <directory>`. Only the platform archives and digest metadata belong in that directory before assembly. Keep the fixture launcher out of the release. See the [coordinated release rehearsal](publishing.md#rehearse-coordinated-native-delivery) for verification and review.

See the [interoperability checks](interop.md) for cross-host and published beta consumer tests.
