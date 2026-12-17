// Feed a TS-written frame to Rust, then decode its independently packed reply
// to the test harness. The Rust peer preserves the original message kind.
import assert from "node:assert/strict";
import { spawnSync } from "node:child_process";
import { Builder, ByteBuffer } from "flatbuffers";
import { notes } from "./dist/schema.js";
import { RpcError, RpcErrorT } from "./dist/errors.js";
import { decode, encode } from "./dist/wire/wire.js";

function pack(value) {
  const builder = new Builder();
  builder.finish(value.pack(builder));
  return builder.asUint8Array();
}

function exchange(frame, prefixHex) {
  const prefix = Buffer.from(prefixHex.replaceAll(" ", ""), "hex");
  const input = encode(frame);
  assert.deepEqual(Buffer.from(input.subarray(0, prefix.length)), prefix);
  const peer = spawnSync("./target/debug/examples/repack", [], { input });
  if (peer.error) throw peer.error;
  assert.equal(peer.status, 0, peer.stderr.toString());
  assert.deepEqual(peer.stdout.subarray(0, prefix.length), prefix);
  const { body, ...metadata } = decode(peer.stdout);
  const { body: original, ...expected } = frame;
  assert.deepEqual(metadata, expected);
  return new ByteBuffer(body);
}

const key = new notes.NoteKeyT("café 📝");
const request = exchange(
  { kind: "request", route: "notes.Notes.Get", id: 0x12345678, body: pack(key) },
  "01010f0078563412 6e6f7465732e4e6f7465732e476574 00",
);
assert.deepEqual(notes.NoteKey.getRootAsNoteKey(request).unpack(), key);

const note = new notes.NoteT(key.key, "A fresh reply\nwith Unicode 日本語");
const response = exchange(
  { kind: "success", id: 0x12345678, body: pack(note) },
  "0102000078563412",
);
assert.deepEqual(notes.Note.getRootAsNote(response).unpack(), note);

const status = new notes.NoteStatusT(false);
const exists = exchange(
  { kind: "success", id: 0xffffffff, body: pack(status) },
  "01020000ffffffff",
);
assert.deepEqual(notes.NoteStatus.getRootAsNoteStatus(exists).unpack(), status);

const error = new RpcErrorT(65535, "réessayer", [...pack(key)], 3000);
const failure = exchange(
  { kind: "error", id: 0x80000001, body: pack(error) },
  "0103000001000080",
);
assert.deepEqual(RpcError.getRootAsRpcError(failure).unpack(), error);
console.log("Wire v1 conformance passed (TypeScript → Rust → TypeScript)");
