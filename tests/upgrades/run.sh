#!/bin/sh
# Use a separate package tree for each generation so beta never sees a patch.
set -eu
cd "$(dirname "$0")/../.."
root=$PWD
templates=$root/src/templates
version=$(node -p 'require("./packages/flat-rpc/package.json").version')
beta=0.1.0-beta.1
current_cli=$root/target/debug/flat-rpc
delivery=$root/target/delivery
tmp=$(mktemp -d)
trap 'rm -rf "$tmp"' EXIT
unset CARGO_TARGET_DIR
export CARGO_PROFILE_DEV_DEBUG=0 CARGO_INCREMENTAL=0
cd "$tmp"
cargo install --locked --debug --root "$tmp/tools" flat-rpc-cli --version "=$beta"

build() (
  mkdir -p "$1/src/bin"
  cd "$1"
  cp "$templates/schema.fbs" .
  echo '{"private":true,"type":"module"}' > package.json
  cp "$templates/responder.rs" src/bin/
  cat "$templates/caller.ts" "$templates/call.ts" > caller.ts
  if [ "$1" = beta ]; then
    "$tmp/tools/bin/flat-rpc" generate schema.fbs --rust src/bindings --ts bindings --offline
    # The beta generator emitted flat_rpc_server paths.
    echo 'extern crate flat_rpc as flat_rpc_server;' > src/lib.rs
    cat "$templates/lib.rs" "$templates/service.rs" >> src/lib.rs
    features='"websocket"'
    runtime="flat-rpc@$beta"
  else
    "$current_cli" generate schema.fbs --rust src/bindings --rust-role both --ts bindings --ts-role both --offline
    cat "$templates/lib.rs" "$templates/service.rs" "$templates/call.rs" > src/lib.rs
    cp "$templates/caller.rs" src/bin/
    cp "$templates/responder.ts" .
    features='"websocket", "server", "client"'
    runtime="$delivery/flat-rpc-$version.tgz"
    mkdir .cargo
    echo '[patch.crates-io]' > .cargo/config.toml
    for name in flat-rpc flat-rpc-core flat-rpc-client flat-rpc-server flat-rpc-websocket; do
      tar -xzf "$delivery/$name-$version.crate"
      printf '%s = { path = "%s/%s-%s" }\n' "$name" "$PWD" "$name" "$version" >> .cargo/config.toml
    done
  fi
  sed "s/@RUNTIME@/version = \"=$2\"/; s/@FEATURES@/$features/" "$templates/Cargo.toml.in" > Cargo.toml
  cargo build --bins
  npm install --ignore-scripts --no-audit --no-fund "$runtime" flatbuffers@25.9.23 typescript@7.0.2 @types/node@22 ws@8.23.3
  node_modules/.bin/tsc --strict --module nodenext --target es2022 --types node --outDir out ./*.ts
)
build beta "$beta"
build current "$version"
node "$root/tests/upgrades/check.mjs"
