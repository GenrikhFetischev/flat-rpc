---
title: Call a TypeScript server from Rust
---

<p class="intro">Install flat-rpc 0.2.0-alpha.3 and make a WebSocket call using packages from crates.io and npm. The Rust client sends a message to a TypeScript server, which returns the same message.</p>

This is an experimental release. Pin the CLI version below to keep the generated code and runtimes in sync. The [0.1 beta tutorial](./tutorial.md) covers the earlier TypeScript client and Rust server.

## Install the CLI

Use stable Rust with Cargo, Node.js 22+ with npm, and curl on macOS or Linux x64. Put Cargo’s bin directory on your PATH. The first run downloads the FlatBuffers compiler. On Linux ARM64, [build the pinned compiler](https://github.com/GenrikhFetischev/flat-rpc/blob/main/docs/native-cli.md) and set `FLATC` to its absolute path.

```Install alpha.3
cargo install flat-rpc-cli --version '=0.2.0-alpha.3' --locked
```

## Make your first call

Start in a directory with room for a new `echo` folder. The CLI writes a schema, a configuration file and both applications. It pins the Rust crate and npm package to `0.2.0-alpha.3`.

```Run Echo
flat-rpc init echo --caller rust --responder typescript --transport websocket
cd echo
flat-rpc verify
```

Expect `hello` on the last line. The verifier generates bindings, installs dependencies and compiles the applications. It starts the TypeScript server on a temporary loopback port, runs the Rust client and stops the server. Use this unauthenticated example for local development.

## Follow the request

1. Open `schema.fbs`. The method `Say(Message):Message` takes a message and returns one.
2. Open `src/lib.rs`. The Rust client sets the text and calls `EchoClient::new(connection.clone()).say(message)`.
3. Open `responder.ts`. The TypeScript handler `say: request => request` returns the decoded message.
4. Change both occurrences of `"hello"` in `src/lib.rs` to `"hi"`. Run `flat-rpc verify` again inside `echo`. The client now checks the new reply and prints `hi`.

## Choose another pairing

Run `flat-rpc init another-app` in the parent directory and choose Rust or TypeScript independently for each role. Choose WebSocket for any pairing or in-memory for two roles in the same language. Run `flat-rpc verify` from the new app directory.

For an existing alpha.1 or alpha.2 Echo project, install the new CLI and use `flat-rpc verify` in the project directory. To upgrade the runtimes too, change the flat-rpc dependencies in the applicable Cargo and npm manifests to `0.2.0-alpha.3` and rerun verification.

The [Next guides](./next.md) follow the development checkout and may describe changes after this release.
