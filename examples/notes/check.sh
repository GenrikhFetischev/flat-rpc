#!/bin/sh
set -eu
cd "$(dirname "$0")/../.."
flatc=${FLATC:-flatc}
if [ "$("$flatc" --version)" != "flatc version 26.12.11" ]; then
  echo "Expected flatc 26.12.11 on PATH or in FLATC" >&2
  exit 1
fi
cargo test --locked
cargo build --locked
dir=examples/notes
out=$dir/generated
mkdir -p "$out"
"$flatc" -b --schema -o "$out" "$dir/schema.fbs"
"$flatc" --rust --ts --gen-object-api -o "$out" "$dir/schema.fbs"
"$flatc" --ts -o "$out" "$dir/comparison.fbs"
"$flatc" --rust --ts --gen-object-api -o "$out" protocol/schemas/errors.fbs
for target in server:rust:rs client:ts:ts; do
  lang=${target#*:}
  file="$out/rpc.${target##*:}"
  set -- -i "$out/schema.bfbs" -s "${target%%:*}" -l "${lang%:*}"
  target/debug/flat-rpc "$@" -o "$file"
  target/debug/flat-rpc "$@" -o "$file.repeat"
  cmp "$file" "$file.repeat"
done
cd "$dir"
npm ci --ignore-scripts --no-audit --no-fund
node_modules/.bin/tsc --strict --module nodenext --target es2022 --outDir dist generated/rpc.ts generated/comparison.ts generated/errors.ts
cargo build --locked
cargo test --locked --test frames
node test.mjs
node compare.mjs
