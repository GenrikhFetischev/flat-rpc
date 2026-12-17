import assert from "node:assert/strict";
import { spawnSync } from "node:child_process";
import { createNotesClient } from "./dist/rpc.js";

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
console.log("Notes RPC round trips passed");
