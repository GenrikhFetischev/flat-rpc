---
title: Next (unreleased)
---

The development branch targets support for Rust and TypeScript in either role. Each connection has one caller and one responder. APIs and generated bindings may change before release.

Try the [RPC playground](./playground.md) to edit a request, inspect its binary frames and trigger a timeout in your browser.

For the published release, follow the [beta tutorial](./tutorial.md). The [parity plan](https://github.com/GenrikhFetischev/flat-rpc/blob/main/docs/specs/08-parity.md) tracks upcoming changes.

## Scaffold and verify an Echo app

These commands use the unreleased CLI and runtimes from a local checkout. On macOS or Linux, install stable Rust, Node.js 22+ with npm, and curl for the first schema compiler download. Start at the repository root with an unused `../echo-demo` path.

```sh
cargo build --locked -p flat-rpc-cli
npm ci
npm run build --workspace flat-rpc
export PATH="$PWD/target/debug:$PATH"
flat-rpc init ../echo-demo --local-runtime . --caller typescript --responder rust --transport websocket
cd ../echo-demo
flat-rpc verify
```

`flat-rpc verify` generates bindings, installs dependencies and builds the app. It starts a temporary Rust responder on the loopback interface, runs the TypeScript caller and prints `hello` when the call succeeds. Run it again from the app directory after editing the schema or code.

To choose the roles interactively, omit `--caller`, `--responder` and `--transport`. WebSocket supports all Rust and TypeScript pairings. Choose `in-memory` when both roles use the same language and you want to run them in one process.
