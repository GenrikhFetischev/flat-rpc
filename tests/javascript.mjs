import assert from "node:assert/strict";
import { execFileSync, spawnSync } from "node:child_process";
import { cpSync, mkdtempSync, readFileSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";

const cwd = mkdtempSync(join(tmpdir(), "flat-rpc-js-"));
try {
  const flatc = execFileSync("target/debug/flat-rpc", ["flatc", "--offline"], { encoding: "utf8" }).trim();
  const options = ["--flatc", flatc, "--cache-dir", join(cwd, "cache")];
  const schema = join(process.cwd(), "examples/notes/schema.fbs");
  writeFileSync(join(cwd, "flat-rpc.toml"), `[schemas]
entry='${schema}'
[javascript]
output='client'
`);
  execFileSync("target/debug/flat-rpc", ["generate", "--config", join(cwd, "flat-rpc.toml"), ...options]);
  execFileSync(flatc, ["-b", "--schema", "--bfbs-builtins", "-o", cwd, schema]);
  const binary = join(cwd, "schema.bfbs");
  for (const role of ["server", "both"]) {
    execFileSync("target/debug/flat-rpc", ["generate", role === "server" ? binary : schema,
      "--js", join(cwd, role), "--js-role", role, "--offline", ...options]);
  }
  for (const role of ["client", "server", "both"]) {
    execFileSync("target/debug/flat-rpc", ["generate", role === "server" ? binary : schema, "--js", join(cwd, role, "rpc.js"),
      "--js-role", role, "--check", ...options]);
  }
  cpSync("tests/services", join(cwd, "services"), { recursive: true });
  const entry = join(cwd, "entry.fbs");
  writeFileSync(entry, 'include "services/notes.fbs";\n');
  execFileSync("target/debug/flat-rpc", ["generate", entry, "--js", join(cwd, "imports"),
    "--js-role", "both", "--offline", ...options]);
  // Equivalent payloads still have different input provenance.
  const differentInput = spawnSync("target/debug/flat-rpc", ["generate", schema,
    "--js", join(cwd, "server"), "--js-role", "server", "--check", ...options], { encoding: "utf8" });
  assert.notEqual(differentInput.status, 0);
  assert.match(differentInput.stderr, /flat-rpc-rpc\.js\.json/);
  const mixed = ["generate", schema, "--ts", join(cwd, "source"),
    "--js", join(cwd, "custom/.bindings.js"), "--js-role", "both", ...options];
  execFileSync("target/debug/flat-rpc", [...mixed, "--offline"]);
  writeFileSync(join(cwd, "custom/.bindings.d.ts"), "stale");
  const check = spawnSync("target/debug/flat-rpc", [...mixed, "--check"], { encoding: "utf8" });
  assert.notEqual(check.status, 0);
  assert.match(check.stderr, /bindings\.d\.ts/);
  const edited = join(cwd, "custom/.bindings.d.ts");
  const conflict = spawnSync("target/debug/flat-rpc", [...mixed, "--offline"], { encoding: "utf8" });
  assert.notEqual(conflict.status, 0);
  assert.match(conflict.stderr, /bindings\.d\.ts/);
  assert.equal(readFileSync(edited, "utf8"), "stale");
  rmSync(edited);
  execFileSync("target/debug/flat-rpc", [...mixed, "--offline"]);
  writeFileSync(join(cwd, "package.json"), '{"type":"module"}');
  cpSync("node_modules/flatbuffers", join(cwd, "node_modules/flatbuffers"), { recursive: true });
  for (const path of ["dist", "package.json"]) {
    cpSync("packages/flat-rpc/" + path, join(cwd, "node_modules/flat-rpc", path), { recursive: true });
  }
  writeFileSync(join(cwd, "run.mjs"), `
import assert from "node:assert/strict";
import { createServer } from "flat-rpc/server";
import { connectInMemory } from "flat-rpc/testing";
import { createClient } from "./client/rpc.js";
import { NotesService } from "./server/rpc.js";
import * as both from "./both/rpc.js";
import "./imports/rpc.js";
import "./custom/.bindings.js";
assert.throws(() => import.meta.resolve("typescript"), { code: "ERR_MODULE_NOT_FOUND" });
for (const api of [{ createClient, NotesService }, both]) {
  const connection = connectInMemory(createServer().register(api.NotesService, {
    get({ key }) { return { text: key }; },
    exists() { return { exists: true }; }
  }));
  assert.equal((await api.createClient(connection.call).notes.get({ key: "sample" })).text, "sample");
  connection.close();
}
`);
  execFileSync(process.execPath, ["run.mjs"], { cwd, stdio: "inherit" });
  writeFileSync(join(cwd, "consumer.ts"), `
import { createClient, type Unary } from "./client/rpc.js";
import { NotesService, type NotesHandler } from "./server/rpc.js";
import * as both from "./both/rpc.js";
import "./imports/rpc.js";
import "./custom/.bindings.js";
import { NoteKeyT } from "./client/notes/note-key.js";
declare const call: Unary;
const handler: NotesHandler = {
  get({ key }) { return { text: key }; },
  async exists() { return { exists: true }; }
};
const shared: both.NotesHandler = handler;
const service: typeof NotesService = both.NotesService;
const key: string | Uint8Array | null = new NoteKeyT("sample").key;
for (const client of [createClient(call), both.createClient(call)]) {
  const text: string | null = (await client.notes.get({ key: "sample" })).text;
  // @ts-expect-error a numeric key is invalid
  await client.notes.get({ key: 42 });
  // @ts-expect-error nullable replies require a check
  const required: string = (await client.notes.get({})).text;
}
`);
  execFileSync(join(process.cwd(), "node_modules/.bin/tsc"),
    ["--strict", "--noEmit", "--module", "NodeNext", "consumer.ts"], { cwd, stdio: "inherit" });
} finally {
  rmSync(cwd, { recursive: true, force: true });
}
