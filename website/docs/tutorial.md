---
title: Read a note from Rust
---

<p class="intro">Build a TypeScript client and a Rust executable in an empty directory. You’ll see the route and the decoded reply for every call.</p>
<p>Use a macOS or Linux shell, stable Rust with Cargo, Node.js with npm (the project pins Node 26.15.1), and curl or flatc 26.12.11. Keep Cargo’s bin directory on PATH. The first build needs internet access.</p>

## 1. Create the project

<p>Run these commands in the same terminal. The Cargo package installs the generator. The npm package supplies the client runtime.</p>

~~~ Terminal · Create project
mkdir hello-notes && cd hello-notes
mkdir src
cargo install flat-rpc-cli --version '=0.1.0-beta.1' --locked
echo '{"private":true,"type":"module"}' > package.json
npm install --ignore-scripts --no-audit --no-fund flat-rpc@0.1.0-beta.1 flatbuffers@25.9.23 typescript@7.0.2
~~~


## 2. Define the contract

<p>Save each file under the name above its code block. All paths are relative to <code>hello-notes</code>. The namespace and service name become the first two parts of every route.</p>

~~~ schema.fbs
namespace notes;

table NoteKey { key:string; }
table Note { key:string; text:string; }
table NoteStatus { exists:bool; }

rpc_service Notes {
  Get(NoteKey):Note;
  Exists(NoteKey):NoteStatus;
}
~~~


## 3. Connect Cargo to the schema

<p>The dependency alias makes the Rust runtime available as <code>flat_rpc_server</code>, the name used by the generated adapter. Cargo runs the build script before compiling your handler.</p>

~~~ Cargo.toml
[package]
name = "hello-notes"
version = "0.1.0"
edition = "2021"
publish = false

[workspace]

[dependencies]
flat-rpc-server = { package = "flat-rpc", version = "=0.1.0-beta.1" }
flatbuffers = "=26.12.11"
tokio = { version = "1", features = ["rt", "macros"] }

[build-dependencies]
flat-rpc-build = "=0.1.0-beta.1"
~~~


~~~ build.rs
fn main() {
    flat_rpc_build::generate("schema.fbs").expect("generate Notes bindings");
}
~~~


## 4. Implement the service

<p>The first two modules load Cargo’s generated files. Store recognizes one key, <code>hello</code>. Get returns an application error for any other key. Exists returns a boolean. The entry point reads one request from stdin and writes only binary data to stdout.</p>

~~~ src/main.rs
mod rpc {
    include!(concat!(env!("OUT_DIR"), "/rpc.rs"));
}
mod schema {
    include!(concat!(env!("OUT_DIR"), "/schema_generated.rs"));
}

use rpc::{Notes, RpcError};
use schema::notes::{NoteKeyT, NoteStatusT, NoteT};
use std::io::{Read, Write};

struct Store;

impl Notes for Store {
    async fn get(
        &self,
        _: &flat_rpc_server::CallContext,
        request: NoteKeyT,
    ) -> Result<NoteT, RpcError> {
        if request.key.as_deref() != Some("hello") {
            return Err(RpcError::Application(1000, "missing note".into()));
        }
        let mut note = NoteT::default();
        note.key = request.key;
        note.text = Some("Hello from Rust".into());
        Ok(note)
    }

    async fn exists(
        &self,
        _: &flat_rpc_server::CallContext,
        request: NoteKeyT,
    ) -> Result<NoteStatusT, RpcError> {
        let mut status = NoteStatusT::default();
        status.exists = request.key.as_deref() == Some("hello");
        Ok(status)
    }
}

// One process per call keeps the fixture independent of any wire envelope.
#[tokio::main(flavor = "current_thread")]
async fn main() -> std::io::Result<()> {
    let route = std::env::args().nth(1).unwrap_or_default();
    let mut bytes = Vec::new();
    std::io::stdin().read_to_end(&mut bytes)?;
    let server = flat_rpc_server::Server::builder()
        .service(rpc::notes_service(&Store))
        .build()
        .unwrap();
    let ctx = flat_rpc_server::CallContext::new(
        1,
        route,
        Default::default(),
        std::time::Instant::now() + server.limits().timeout,
    );
    match server.router().dispatch(ctx, &bytes).await {
        Ok(response) => std::io::stdout().write_all(&response),
        Err(error) => {
            eprintln!(
                "{}",
                match error {
                    RpcError::Application(_, message) => message,
                    RpcError::Internal => "internal error".into(),
                    RpcError::InvalidRequest => "invalid request".into(),
                    RpcError::UnknownMethod => "unknown method".into(),
                }
            );
            std::process::exit(1)
        }
    }
}
~~~


## 5. Generate and compile

<p>The CLI resolves the pinned FlatBuffers compiler on first use. TypeScript emits JavaScript into <code>dist</code>. Cargo builds the executable under <code>target/debug</code>.</p>

~~~ Terminal · Compile
flat-rpc generate schema.fbs --ts generated
node_modules/.bin/tsc --strict --module nodenext --target es2022 --outDir dist generated/rpc.ts
cargo build
~~~


## 6. Send three calls

<p>The generated TypeScript client takes a function that exchanges bytes. This Node script passes the route as an argument and the payload as stdin. It starts a process per request and blocks while it runs, so keep this adapter local.</p>

~~~ client.mjs
import { execFileSync } from "node:child_process";
import { createNotesClient } from "./dist/rpc.js";

const notes = createNotesClient(async (route, input) => {
  console.log(route);
  return execFileSync("./target/debug/hello-notes", [route], { input });
});

const key = { key: "hello" };
console.log((await notes.get(key)).text);
console.log((await notes.exists(key)).exists);
console.log((await notes.exists({ key: "missing" })).exists);
~~~


~~~ Terminal · Send calls
node client.mjs
~~~


~~~ Expected output
notes.Notes.Get
Hello from Rust
notes.Notes.Exists
true
notes.Notes.Exists
false
~~~

<p>Change the last key to <code>hello</code> and run the script again. Only the last result changes. Try Get with a missing key and the process exits with an error. This simple adapter loses the numeric error code. The WebSocket transport preserves it.</p>
<details><summary>Build or execution failed?</summary><p>Run <code>flat-rpc flatc</code> to check compiler resolution. Unset an incompatible FLATC override. If Node cannot find the executable, check <code>cargo build</code> succeeded and that CARGO_TARGET_DIR hasn’t redirected the output. If a method is missing after editing the schema, repeat step 5.</p></details>
