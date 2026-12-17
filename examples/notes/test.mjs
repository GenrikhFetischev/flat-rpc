import { Builder } from "flatbuffers";
import { NoteT } from "./dist/services/notes.js";
import assert from "node:assert/strict";
import { spawnSync } from "node:child_process";
import { createNotesClient } from "./dist/rpc.js";
import { createClient } from "./dist/services/rpc.js";
import { createConnection, RpcError } from "flat-rpc";
import { encode, decode } from "flat-rpc/wire";

async function call(route, input) {
  const result = spawnSync("./target/debug/notes-server", [route], { input });
  if (result.error) throw result.error;
  if (result.status !== 0) throw new Error(result.stderr.toString());
  return result.stdout;
}

const notes = createNotesClient(call);
const key = { key: "hello" };
assert.equal((await notes.get(key)).text, "Hello from Rust");
assert.equal((await notes.exists(key)).exists, true);
await assert.rejects(notes.get({ key: "absent" }), /missing note/);
assert.equal((await notes.exists({ key: "absent" })).exists, false);
await assert.rejects(call("notes.Notes.Get", new Uint8Array(2)), /invalid request/);
await assert.rejects(call("notes.Notes.Fake", new Uint8Array()), /unknown method/);

const echo = createClient(async (route, bytes) => {
  assert.equal(route, "notes.Notes.Preview");
  return bytes;
});
assert.deepEqual(await echo.notes.preview({ scope: { label: "team" } }), {
  key: null, scope: { label: "team", level: 3 },
});

const sent = [];
const connection = createConnection({
  bufferedAmount: 0,
  send(bytes) { sent.push(decode(bytes)); },
  close() {},
});
const client = createClient(connection.call);
const active = client.notes.get(key);
const archived = client.safe.archive.get(key);
assert.deepEqual(sent.map(({ id, route }) => [id, route]), [
  [1, "notes.Notes.Get"], [2, "notes.Archive.Get"],
]);
for (const frame of sent.reverse()) {
  const builder = new Builder();
  builder.finish(new NoteT(frame.route).pack(builder));
  const body = builder.asUint8Array();
  connection.receive(encode({ kind: "success", id: frame.id, body }));
}
assert.deepEqual(await active, { text: "notes.Notes.Get" });
assert.deepEqual(await archived, { ok: true, value: { text: "notes.Archive.Get" } });
const broken = client.safe.archive.get(key);
const healthy = client.notes.get(key);
connection.receive(encode({ kind: "success", id: 3, body: Uint8Array.of(1, 2, 3) }));
const failure = await broken;
assert.equal(failure.ok, false);
assert.ok(failure.error instanceof RpcError);
assert.equal(failure.error.code, "InvalidResponse");
const valid = new Builder();
valid.finish(new NoteT("ok").pack(valid));
connection.receive(encode({ kind: "success", id: 4, body: valid.asUint8Array() }));
assert.deepEqual(await healthy, { text: "ok" });
connection.close();
console.log("Notes RPC round trips passed");
