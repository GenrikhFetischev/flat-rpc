#!/bin/sh
set -eu
cd "$(dirname "$0")/../.."
browser=${1:-}
cargo build --locked -p flat-rpc-cli
flatc=$(target/debug/flat-rpc flatc)
export FLATC="$flatc"
cargo test --locked -p flat-rpc-cli -p flat-rpc-compiler -p flat-rpc-build
dir=examples/notes
out=$dir/generated
target/debug/flat-rpc generate --config "$dir/flat-rpc.toml"
target/debug/flat-rpc generate "$dir/schema.fbs" --rust "$out/rpc.rs" --ts "$out/rpc.ts" --check
target/debug/flat-rpc generate tests/integration/scalars/schema.fbs --rust "$out/scalars" --ts "$out/scalars"
target/debug/flat-rpc generate "$dir/crud.fbs" --rust "$out/crud" --ts "$out/crud"
target/debug/flat-rpc generate tests/services/notes.fbs --rust "$out/services" --ts "$out/services"
"$flatc" --ts -o "$out" "$dir/comparison.fbs"
"$flatc" --rust --ts --gen-object-api -o "$out" protocol/schemas/errors.fbs
cd "$dir"
npm ci --ignore-scripts --no-audit --no-fund
wire=../../packages/flat-rpc
node_modules/.bin/tsc --strict --module nodenext --target es2022 --declaration --outDir "$wire/dist" "$wire/src/websocket.ts" "$wire/src/verify.ts"
node_modules/.bin/tsc --strict --module nodenext --target es2022 --outDir dist generated/schema.ts generated/rpc.ts generated/crud/rpc.ts generated/services/rpc.ts generated/scalars/rpc.ts generated/comparison.ts generated/errors.ts
node_modules/.bin/tsc --strict --module nodenext --target es2022 --noEmit consumer.ts
cargo build --locked --bins --example repack --example scalars
cargo test --locked --example scalars --test frames --test dispatch --test services --test context --test generation
node test.mjs
node scalars.mjs
node verification.mjs
node compare.mjs
node conformance.mjs
if [ "$browser" = "--browser" ]; then
  cargo build --locked --example websocket
  if [ -z "${BROWSER_CHANNEL:-}" ]; then
    node_modules/.bin/playwright install --only-shell chromium
  fi
  node --test browser.mjs
fi
