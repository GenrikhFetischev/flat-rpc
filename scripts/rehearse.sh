#!/bin/sh
# Use a clean consumer outside the checkout. Only extracted crates are patched.
set -eu
cd "$(dirname "$0")/.."
root=$PWD
version=$(node -p 'require("./packages/flat-rpc/package.json").version')
tmp=$(mktemp -d)
trap 'rm -rf "$tmp"' EXIT
node --test scripts/*.test.mjs
compiler=$(target/debug/flat-rpc flatc --offline)
"$compiler" --rust -o "$tmp" protocol/schemas/errors.fbs
cmp "$tmp/errors_generated.rs" crates/flat-rpc-core/src/errors_generated.rs
cargo package --workspace --locked --no-verify --allow-dirty
mkdir -p "$tmp/.cargo" "$tmp/src"
config="$tmp/.cargo/config.toml"
echo '[patch.crates-io]' > "$config"
for name in $(cargo metadata --no-deps --format-version 1 --locked | node -p 'JSON.parse(require("fs").readFileSync(0)).packages.map(p => p.name).join(" ")'); do
  archive="$root/target/package/$name-$version.crate"
  tar -xzf "$archive" -C "$tmp"
  dir="$tmp/$name-$version"
  test ! -e "$dir/node_modules"
  cmp LICENSE-APACHE "$dir/LICENSE-APACHE"
  cmp LICENSE-MIT "$dir/LICENSE-MIT"
  if [ "$name" != flat-rpc-cli ]; then
    printf '%s = { path = "%s" }\n' "$name" "$dir" >> "$config"
  fi
done
npm pack --workspace flat-rpc --pack-destination "$tmp"
node tests/responders.mjs
node tests/javascript.mjs
cp examples/notes/schema.fbs examples/notes/build.rs "$tmp/"
cp examples/notes/src/main.rs "$tmp/src/"
cd "$tmp"
export CARGO_TARGET_DIR="$tmp/target"
cargo install --debug --root "$tmp/tools" --path "flat-rpc-cli-$version" --config "$config"
export FLAT_RPC_CLI="$tmp/tools/bin/flat-rpc"
FLATC=$("$FLAT_RPC_CLI" flatc --offline)
export FLATC
# Test the installed CLI and registry-style manifests against extracted crates.
"$FLAT_RPC_CLI" init echo --caller rust --responder rust --transport in-memory
(
  cd echo
  "$FLAT_RPC_CLI" verify >reply.txt
  grep -qx hello reply.txt
)
# Give the documented --local-runtime path only the extracted release artifacts.
mkdir -p tutorials/runtime/crates tutorials/runtime/packages/flat-rpc
ln -s "$tmp/flat-rpc-$version" tutorials/runtime/crates/flat-rpc
tar -xzf "flat-rpc-$version.tgz" -C tutorials/runtime/packages/flat-rpc --strip-components=1
(
  cd tutorials/runtime
  PATH="$tmp/tools/bin:$PATH" node "$root/website/echo.mjs"
)
cat > Cargo.toml <<TOML
[package]
name = "installed-notes"
version = "0.0.0"
edition = "2021"

[dependencies]
flat-rpc-server = { package = "flat-rpc", version = "=$version" }
flatbuffers = "=26.12.11"
tokio = { version = "1", features = ["rt", "macros"] }

[build-dependencies]
flat-rpc-build = "=$version"
TOML
cargo build
cargo build --features flat-rpc-server/websocket
echo '{"private":true,"type":"module"}' > package.json
npm install --ignore-scripts --no-audit --no-fund "./flat-rpc-$version.tgz" flatbuffers@25.9.23 typescript@7.0.2
cmp "$root/LICENSE-MIT" node_modules/flat-rpc/LICENSE-MIT
cmp "$root/LICENSE-APACHE" node_modules/flat-rpc/LICENSE-APACHE
node --input-type=module -e 'delete globalThis.WebSocket; await import("flat-rpc"); await import("flat-rpc/websocket")'
node_modules/.bin/flat-rpc generate schema.fbs --ts generated --offline
node_modules/.bin/flat-rpc generate schema.fbs --ts generated --check --offline
node_modules/.bin/tsc --strict --module nodenext --target es2022 --outDir dist generated/rpc.ts
cat > check.mjs <<'JS'
import assert from "node:assert/strict";
import { execFileSync } from "node:child_process";
import { createNotesClient } from "./dist/rpc.js";
const client = createNotesClient(async (route, input) =>
  execFileSync("./target/debug/installed-notes", [route], {input}));
assert.equal((await client.get({key: "hello"})).text, "Hello from Rust");
assert.equal((await client.exists({key: "hello"})).exists, true);
JS
node check.mjs
# Keep the original installed client while upgrading the server schema.
cp schema.fbs prior.fbs
sed 's/text:string;/text:string; revision:uint;/' prior.fbs > schema.fbs
"$FLATC" --conform prior.fbs schema.fbs
cargo build
node check.mjs
echo "Installed artifact and additive schema checks passed for $version"
