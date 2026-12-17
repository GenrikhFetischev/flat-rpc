// Spec 01 experiment. Compare the same already-serialized body in both layouts.
import assert from "node:assert/strict";
import { Builder, ByteBuffer } from "flatbuffers";
import { Envelope, Probe } from "./dist/comparison.js";
import { notes } from "./dist/schema.js";

function pack(value) {
  const b = new Builder();
  b.finish(value.pack(b));
  return b.asUint8Array();
}

function fixed(route, kind, body, aligned = true) {
  const end = 8 + route.length;
  const start = aligned ? Math.ceil(end / 8) * 8 : end;
  const bytes = new Uint8Array(start + body.length);
  const view = new DataView(bytes.buffer);
  bytes.set([1, kind]);
  view.setUint16(2, route.length, true);
  view.setUint32(4, 1, true);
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

console.log("Case / body / original / aligned / FlatBuffers (bytes)");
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
