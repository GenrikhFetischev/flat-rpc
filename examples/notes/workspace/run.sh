#!/bin/sh
set -eu
cd "$(dirname "$0")/../../.."
case "${1:-}" in
  node|rust|test) ;;
  *) echo "Usage: $0 node|rust|test" >&2; exit 2 ;;
esac
npm ci --ignore-scripts --no-audit --no-fund
npm run build -w flat-rpc
cargo build --locked -p flat-rpc-cli
cd examples/notes
npm ci --ignore-scripts --no-audit --no-fund
export FLATC="$(../../target/debug/flat-rpc flatc)"
../../target/debug/flat-rpc generate workspace/desk.fbs \
  --rust generated/desk --rust-role both --ts generated/desk --ts-role both
cargo build --locked --example notes
if [ "$1" = test ]; then
  if [ -z "${BROWSER_CHANNEL:-}" ]; then
    node_modules/.bin/playwright install --only-shell chromium
  fi
  exec node --test workspace/test.mjs
fi
exec node workspace/start.mjs "$1"
