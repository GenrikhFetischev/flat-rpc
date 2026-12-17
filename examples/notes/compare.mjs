// Spec 01 experiment. Compare the same already-serialized body in both layouts.
import { readFileSync, writeFileSync } from "node:fs";
import assert from "node:assert/strict";
import { Builder, ByteBuffer } from "flatbuffers";
import { Envelope, Probe } from "./dist/comparison.js";
import { RpcError, RpcErrorT } from "./dist/errors.js";
import { notes } from "./dist/schema.js";

function pack(value) {
  const b = new Builder();
  b.finish(value.pack(b));
  return b.asUint8Array();
}

function fixed(route, kind, body, aligned = true, id = 1) {
  const end = 8 + route.length;
  const start = aligned ? Math.ceil(end / 8) * 8 : end;
  const bytes = new Uint8Array(start + body.length);
  const view = new DataView(bytes.buffer);
  bytes.set([1, kind]);
  view.setUint16(2, route.length, true);
  view.setUint32(4, id, true);
  bytes.set(new TextEncoder().encode(route), 8);
  bytes.set(body, start);
  return { bytes, payload: bytes.subarray(start) };
}

function native(route, kind, body) {
  const b = new Builder(body.length + 256);
  const name = b.createString(route);
  const vector = Envelope.createBodyVector(b, body);
  b.finish(Envelope.createEnvelope(b, 1, kind, 1, name, vector));
  const bytes = b.asUint8Array();
  const frame = Envelope.getRootAsEnvelope(new ByteBuffer(bytes));
  assert.equal(frame.route(), route);
  assert.equal(frame.kind(), kind);
  assert.equal(frame.callId(), 1);
  assert.equal(frame.version(), 1);
  assert.deepEqual(frame.bodyArray(), body);
  return bytes;
}

const get = "notes.Notes.Get";
const probe = new Builder();
probe.finish(Probe.createProbe(probe, Probe.createSamplesVector(probe, [3.5])));
const samples = probe.asUint8Array();
const read = bytes => Probe.getRootAsProbe(new ByteBuffer(bytes)).samplesArray()[0];
assert.throws(() => read(fixed(get, 1, samples, false).payload), RangeError);
const aligned = fixed(get, 1, samples);
assert.equal(read(aligned.payload), 3.5);
const shifted = new Uint8Array(aligned.bytes.length + 1);
shifted.set(aligned.bytes, 1);
const slice = shifted.subarray(1 + aligned.payload.byteOffset);
assert.equal(read(slice.byteOffset % 8 ? new Uint8Array(slice) : slice), 3.5);

const directory = new URL("../../protocol/fixtures/", import.meta.url);
function fixture(name, bytes) {
  const file = new URL(name, directory);
  if (process.argv.includes("--write")) writeFileSync(file, bytes);
  assert.deepEqual(new Uint8Array(readFileSync(file)), bytes, name);
}

const details = pack(new notes.NoteKeyT("absent"));
const error = pack(new RpcErrorT(1000, "missing note", [...details]));
console.log("Case / body / v1 (bytes)");
for (const [label, route, kind, id, body] of [
  ["error", "", 3, 3, error],
  ["get", get, 1, 1, pack(new notes.NoteKeyT("hello"))],
  ["note", "", 2, 1, pack(new notes.NoteT("hello", "Hello from Rust"))],
  ["exists", "", 2, 2, pack(new notes.NoteStatusT(true))],
]) {
  const frame = fixed(route, kind, body, true, id);
  fixture(label + ".bin", frame.bytes);
  console.log(label, body.length, frame.bytes.length);
}

// Retain the original experiment to reproduce the historical table in Spec 01.
console.log("Historical case / body / original / aligned / FlatBuffers (bytes)");
for (const [label, route, kind, body] of [
  ["Get", get, 1, pack(new notes.NoteKeyT("hello"))],
  ["Note", get, 2, pack(new notes.NoteT("hello", "Hello from Rust"))],
  ["Exists", "notes.Notes.Exists", 2, pack(new notes.NoteStatusT(true))],
  ["Error", get, 3, new Uint8Array([3, 0, ...new TextEncoder().encode("missing note")])],
  ["Large", get, 2, pack(new notes.NoteT("hello", "x".repeat(65536)))],
]) {
  const frame = fixed(route, kind, body);
  assert.deepEqual(frame.payload, body);
  console.log(label, body.length, fixed(route, kind, body, false).bytes.length,
    frame.bytes.length, native(route, kind, body).length);
}

// Keep large boundary cases as recipes so the corpus stays small.
const cases = JSON.parse(readFileSync(new URL("cases.json", directory), "utf8"));
for (const { field, limit, sizes } of cases.boundaries) {
  assert.equal(limit, { message: 4096, details: 65536, frame: 1048576 }[field]);
  assert.deepEqual(sizes, [limit, limit + 1]);
  for (const size of sizes) {
    if (field === "frame") {
      const note = pack(new notes.NoteT("hello", "x".repeat(1048524)));
      const full = fixed("", 2, note).bytes;
      assert.equal(full.length, limit);
      const bytes = size === limit ? full : Buffer.concat([full, Buffer.alloc(1)]);
      assert.equal(bytes.length, size);
      continue;
    }
    const message = field === "message" ? "é".repeat(2048) + "x".repeat(size - limit) : null;
    const data = field === "details" ? Array(size).fill(0) : [];
    const body = pack(new RpcErrorT(1000, message, data));
    const decoded = RpcError.getRootAsRpcError(new ByteBuffer(body));
    assert.equal(field === "message" ? Buffer.byteLength(decoded.message()) : decoded.detailsLength(), size);
  }
}

assert.deepEqual(cases.truncateHeaderTo, [0, 1, 2, 3, 4, 5, 6, 7]);
for (const { base, offset, hex, keep } of cases.invalid) {
  const bytes = readFileSync(new URL(base + ".bin", directory));
  if (keep !== undefined) {
    assert.ok(keep < bytes.length);
  } else {
    assert.match(hex, /^(?:[0-9a-f]{2})+$/);
    const patch = Buffer.from(hex, "hex");
    assert.ok(offset + patch.length <= bytes.length);
    assert.notDeepEqual(bytes.subarray(offset, offset + patch.length), patch);
  }
}
