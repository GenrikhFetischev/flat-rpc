#!/bin/sh
# Check generated declarations and runtime imports outside the workspace.
set -eu
root=$PWD
version=$(node -p 'require("./packages/flat-rpc/package.json").version')
tmp=$(mktemp -d)
trap 'rm -rf "$tmp"' EXIT
cd "$tmp"
printf '%s\n' '{"type":"module","private":true}' >package.json
npm install --ignore-scripts --no-audit --no-fund "$root/target/delivery/flat-rpc-$version.tgz" \
  "typescript@$1" flatbuffers@25.9.23 ws@8.23.3 @types/ws@8.18.2 @types/node@22.20.8
node --version
node_modules/.bin/tsc --version
"$root/target/debug/flat-rpc" generate "$root/examples/notes/schema.fbs" \
  --ts bindings --ts-role both --offline
node_modules/.bin/tsc --strict --module nodenext --target es2022 --outDir out bindings/*.ts
node --input-type=module <<'JS'
import assert from "node:assert/strict";
import { createConnection } from "flat-rpc";
import { createNodeServer } from "flat-rpc/node";
import { createClient } from "./out/rpc-client.js";
for (const api of [createConnection, createNodeServer, createClient]) assert.equal(typeof api, "function");
JS
