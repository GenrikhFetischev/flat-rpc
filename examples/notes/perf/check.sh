#!/bin/sh
set -eu
cd "$(dirname "$0")/../../.."
target/debug/flat-rpc generate examples/notes/bench.fbs --ts examples/notes/generated/bench
cd examples/notes
node_modules/.bin/tsc --strict --module nodenext --target es2022 --noEmit perf/*.ts
cargo build --locked --release --example benchmark
node perf/run.mjs
