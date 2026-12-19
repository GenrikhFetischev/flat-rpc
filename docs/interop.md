# Interoperability checks

The [Check workflow](../.github/workflows/check.yml) tests the artifacts built for the current commit. These checks cover experimental APIs. Release qualification and support commitments remain separate.

## Which combinations run?

| Check | Coverage |
| --- | --- |
| [Next tutorials](../website/docs/next.md) | The package rehearsal runs all four WebSocket pairings with the installed CLI and extracted runtimes. The [host walkthrough](../website/docs/hosts.md) uses the delivery npm tarball and a compiled TypeScript caller against Node.js, Bun, Deno and local Workers. |
| [Current applications](../tests/matrix/run.mjs) | Rust and Node callers plus Chromium, Firefox and WebKit each call Rust, Node, Bun, Deno and Workers responders over WebSocket. The Workers test uses Miniflare with workerd and compatibility date 2026-07-30. |
| [Published beta](../tests/upgrades/run.sh) | The actual 0.1.0-beta.1 TypeScript caller calls current JavaScript and Rust responders. Current Rust and TypeScript callers call the published beta Rust responder. Each path must return `hello`. |
| [Native installation](../scripts/native-test.mjs) | On each [native target](native-cli.md), npm discovers the platform dependency. The test runs the installed executable without Cargo, generates Rust, TypeScript and JavaScript, checks offline reuse and scaffolds a mixed-language app. JavaScript emit uses curl and tar to provision the pinned TypeScript emitter on first use. |
| [Compiler consumer](../scripts/compiler-consumer.sh) | The Ubuntu jobs pair Node 22 with TypeScript 6.0.3 and Rust 1.89.0, Node 24 and 26 with TypeScript 7.1.2 and stable Rust. Each checks the locked Rust workspace and compiles generated bindings against the packed runtime. |

The browser versions come from the locked Playwright install. CI logs the actual browser and host versions. Rust 1.89.0 is a tested floor for the locked workspace on Linux. Future unlocked dependencies may require newer versions.

## Reproduce the packed checks

Use a clean checkout of the same commit, the repository Node version, stable Rust, curl, tar and a POSIX shell. Download the [delivery rehearsal](publishing.md#rehearse-coordinated-native-delivery) artifact for the run and extract it under `target/` so `target/delivery/plan.json` exists. Verify its commit and checksums before using it. The example uses Linux. On macOS substitute `shasum -a 256 -c SHA256SUMS`.

```sh
(cd target/delivery && sha256sum --check SHA256SUMS)
cargo build --locked -p flat-rpc-cli
export FLATC="$(target/debug/flat-rpc flatc)"
npm ci --ignore-scripts --prefix packages/flat-rpc/test/workers
packages/flat-rpc/test/workers/node_modules/.bin/playwright install --with-deps chromium firefox webkit
npm install --prefix "$PWD/target/hosts" bun@1.4.5 deno@2.9.9
export PATH="$PWD/target/hosts/node_modules/.bin:$PATH"
sh scripts/compiler-consumer.sh 6.0.3
sh scripts/compiler-consumer.sh 7.1.2
node website/hosts.mjs
node tests/matrix/run.mjs
sh tests/upgrades/run.sh
```

The tests install npm tarballs and extract current Rust crates into temporary consumer projects. Only current projects use local Cargo patches. The beta compiler, runtime and responder dependencies come from registries at their exact beta version. Network access is required for those downloads and for third-party tools. Worker execution is local and needs no Cloudflare credentials.
