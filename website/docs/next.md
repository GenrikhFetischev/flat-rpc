---
title: Make your first remote call
---

<p class="intro">Build a client and a server that share one FlatBuffers schema. flat-rpc generates the code that lets the client call a server method and receive a typed reply.</p>

In this tutorial you’ll run two processes. The caller sends a message over WebSocket, the Echo handler returns it, and the caller prints <code>hello</code>. Choose Rust or TypeScript independently for each process.

Try the [RPC playground](./playground.md) to edit a request, inspect its binary frames and trigger a timeout in your browser.

Both languages support both roles starting with 0.2.0-alpha.1. These Next examples use the development checkout and require the newer `flat-rpc verify` command introduced in 0.2.0-alpha.2. For the older TypeScript-to-Rust workflow, follow the [beta tutorial](./tutorial.md). See the [parity plan](https://github.com/GenrikhFetischev/flat-rpc/blob/main/docs/specs/08-parity.md) for upcoming changes.

## Scaffold and verify an Echo app

On macOS or Linux x64, install stable Rust, Node.js 22+ with npm, and curl for the first schema compiler download. On Linux ARM64, [build the pinned compiler](https://github.com/GenrikhFetischev/flat-rpc/blob/main/docs/native-cli.md) first and set `FLATC` to its absolute path. Build the unreleased CLI and runtimes once from the repository root.

```Build from the checkout
cargo build --locked -p flat-rpc-cli
npm ci
npm run build --workspace flat-rpc
export PATH="$PWD/target/debug:$PATH"
```

Choose a caller and responder below. Run each block from the checkout in the same shell. Use a fresh destination each time. The parentheses keep your shell in the checkout. Keep the checkout in place because `--local-runtime .` records its path.

Each example sends `{ text: "hello" }` to `demo.Echo.Say`. The responder returns the message unchanged. Expect `hello` on the last line. The first run downloads dependencies and may take longer.

### TypeScript caller and Rust responder

```TypeScript to Rust
flat-rpc init ../echo-ts-rs --local-runtime . --caller typescript --responder rust --transport websocket
(cd ../echo-ts-rs && flat-rpc verify)
```

In `../echo-ts-rs/caller.ts`, find `createClient(connection.call).echo.say`. Follow it to the `Echo` implementation in `src/lib.rs`. Both sides derive their types from the same `schema.fbs`.

### Rust caller and TypeScript responder

```Rust to TypeScript
flat-rpc init ../echo-rs-ts --local-runtime . --caller rust --responder typescript --transport websocket
(cd ../echo-rs-ts && flat-rpc verify)
```

Open `../echo-rs-ts/src/lib.rs` to see how the caller builds a `MessageT`. In `responder.ts`, the registered `say` handler receives the decoded object and returns it directly.

### Rust caller and Rust responder

```Rust to Rust
flat-rpc init ../echo-rs-rs --local-runtime . --caller rust --responder rust --transport websocket
(cd ../echo-rs-rs && flat-rpc verify)
```

Compare `src/bin/caller.rs` and `src/bin/responder.rs` inside `../echo-rs-rs`. Each executable owns its socket. They share the bindings and the application code in `src/lib.rs`.

### TypeScript caller and TypeScript responder

```TypeScript to TypeScript
flat-rpc init ../echo-ts-ts --local-runtime . --caller typescript --responder typescript --transport websocket
(cd ../echo-ts-ts && flat-rpc verify)
```

In `../echo-ts-ts/caller.ts`, change both occurrences of `"hello"` to `"hi"`. Run `flat-rpc verify` inside the app again and expect `hi`. Restore `"hello"` and rerun `flat-rpc verify` to rebuild the caller before trying the host examples.

## What verification does

`flat-rpc verify` generates bindings, installs dependencies and builds the app. It starts a temporary loopback responder on an OS-assigned port, runs the caller and stops the responder. Use this unauthenticated setup for local development only. If generation reports an edited binding, move your edits into application code before regenerating.

To choose the roles interactively, omit `--caller`, `--responder` and `--transport`. WebSocket supports all Rust and TypeScript pairings. Choose `in-memory` when both roles use the same language and you want to run them in one process.

Next, [run Echo on four JavaScript hosts](./hosts.md) or [configure and deploy your own service](./operations.md).
