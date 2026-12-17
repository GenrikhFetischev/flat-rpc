#!/bin/sh
set -eu
cd "$(dirname "$0")/../.."
browser=${1:-}
flatc=${FLATC:-flatc}
if [ "$("$flatc" --version)" != "flatc version 26.12.11" ]; then
  echo "Expected flatc 26.12.11 on PATH or in FLATC" >&2
  exit 1
fi
# Cargo runs the codec build script from its own crate directory.
FLATC=$(command -v "$flatc")
case "$FLATC" in
  /*) ;;
  *) FLATC="$PWD/$FLATC" ;;
esac
export FLATC
cargo test --locked
cargo build --locked
dir=examples/notes
out=$dir/generated
mkdir -p "$out"
"$flatc" -b --schema --bfbs-builtins -o "$out" "$dir/schema.fbs"
"$flatc" --rust --ts --gen-object-api -o "$out" "$dir/schema.fbs"
"$flatc" --ts -o "$out" "$dir/comparison.fbs"
"$flatc" --rust --ts --gen-object-api -o "$out" protocol/schemas/errors.fbs
multi="$out/services"
"$flatc" -b --schema --bfbs-builtins -o "$multi" tests/services/notes.fbs
"$flatc" --gen-all --rust --ts --gen-object-api -o "$multi" tests/services/notes.fbs
for target in server:rust:rs client:ts:ts; do
  lang=${target#*:}
  file="$out/rpc.${target##*:}"
  set -- -i "$out/schema.bfbs" -s "${target%%:*}" -l "${lang%:*}"
  target/debug/flat-rpc "$@" -o "$file"
  target/debug/flat-rpc "$@" -o "$file.repeat"
  target/debug/flat-rpc -i "$multi/notes.bfbs" -s "${target%%:*}" -l "${lang%:*}" -o "$multi/rpc.${target##*:}"
  cmp "$file" "$file.repeat"
done
cd "$dir"
npm ci --ignore-scripts --no-audit --no-fund
node_modules/.bin/tsc --strict --module nodenext --target es2022 --outDir dist generated/schema.ts generated/rpc.ts generated/services/rpc.ts generated/comparison.ts generated/errors.ts
node_modules/.bin/tsc --strict --module nodenext --target es2022 --noEmit consumer.ts
wire=../../packages/flat-rpc/src
node_modules/.bin/tsc --strict --module nodenext --target es2022 --rootDir "$wire" --outDir dist/wire "$wire/client.ts"
cargo build --locked --bins --example repack
cargo test --locked --test frames --test dispatch --test services --test context
node test.mjs
node compare.mjs
node conformance.mjs
if [ "$browser" = "--browser" ]; then
  cargo build --locked --example websocket
  if [ -z "${BROWSER_CHANNEL:-}" ]; then
    node_modules/.bin/playwright install --only-shell chromium
  fi
  node --test browser.mjs
fi
