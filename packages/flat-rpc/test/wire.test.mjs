import { Builder } from "flatbuffers";
import { test } from "node:test";
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { encode, decode } from "../dist/wire.js";

const fixtures = new URL("../../../protocol/fixtures/", import.meta.url);
const read = name => readFileSync(new URL(name + ".bin", fixtures));

test("canonical frames round trip even in shifted views", () => {
  for (const [file, kind, id, offset] of [
    ["get", "request", 1, 24],
    ["note", "success", 1, 8],
    ["exists", "success", 2, 8],
    ["error", "error", 3, 8],
  ]) {
    const bytes = read(file);
    for (const shift of [0, 1, 7, 8]) {
      const storage = Buffer.alloc(bytes.length + shift + 1);
      storage.set(bytes, shift);
      const frame = decode(storage.subarray(shift, shift + bytes.length));
      assert.equal(frame.id, id);
      assert.equal(frame.kind, kind);
      assert.equal(frame.route, kind === "request" ? "notes.Notes.Get" : undefined);
      assert.equal(frame.body.byteOffset % 8, 0);
      assert.equal(frame.body.buffer === storage.buffer, shift % 8 === 0);
      assert.deepEqual(Buffer.from(frame.body), bytes.subarray(offset));
      assert.deepEqual(Buffer.from(encode(frame)), bytes);
    }
  }
});

const corpus = JSON.parse(readFileSync(new URL("cases.json", fixtures)));

test("malformed frames fail before dispatch", () => {
  for (const n of corpus.truncateHeaderTo) {
    assert.throws(() => decode(read("get").subarray(0, n)), /invalid frame/);
  }
  for (const c of corpus.invalid) {
    const bytes = read(c.base);
    if (c.hex) bytes.set(Buffer.from(c.hex, "hex"), c.offset);
    assert.throws(() => decode(bytes.subarray(0, c.keep)), /invalid frame/, c.case);
  }
});

test("reject invalid outbound metadata and preserve the largest call ID", () => {
  const request = decode(read("get"));
  for (const id of [-1, 0, 0x100000000, 1.5, NaN]) {
    assert.throws(() => encode({ ...request, id }), /invalid frame/);
  }
  for (const route of ["A","a..b","a.1","a.é","a.b\n","a."+"b".repeat(254)]) {
    assert.throws(() => encode({ ...request, route }), /invalid frame/);
  }
  const max = { ...request, id: 0xffffffff, route: "_." + "a".repeat(253) };
  assert.equal(decode(encode(max)).id, max.id);
  assert.throws(() => encode({ ...request, kind: "success" }), /invalid frame/);
});

// Construct error payloads using the upstream builder independently of the verifier.
function errorBody(field, n) {
  const b = new Builder();
  const vector = field === "message"
    ? b.createString("é".repeat(Math.floor(n / 2)) + "x".repeat(n % 2))
    : b.createByteVector(new Uint8Array(n));
  b.startObject(4);
  b.addFieldOffset(field === "message" ? 1 : 2, vector, 0);
  b.addFieldInt16(0, 1000, 0);
  b.finish(b.endObject());
  return b.asUint8Array();
}

test("limits apply in both directions and count UTF-8 bytes", () => {
  for (const { field, limit, sizes } of corpus.boundaries) {
    for (const n of sizes) {
      const body = field === "frame" ? new Uint8Array(n - 8) : errorBody(field, n);
      const kind = field === "frame" ? "success" : "error";
      const bytes = Buffer.concat([Buffer.from([1, kind === "success" ? 2 : 3, 0, 0, 1, 0, 0, 0]), body]);
      const frame = { kind, id: 1, body };
      if (n <= limit) {
        assert.deepEqual(Buffer.from(encode(frame)), bytes);
        assert.equal(decode(bytes).body.length, body.length);
      } else {
        assert.throws(() => encode(frame), /invalid frame/, field);
        assert.throws(() => decode(bytes), /invalid frame/, field);
      }
    }
  }
  const bytes = read("get");
  for (const limit of [bytes.length - 1, NaN, -1, Infinity]) {
    assert.throws(() => encode(decode(bytes), limit), /invalid frame/);
    assert.throws(() => decode(bytes, limit), /invalid frame/);
  }
  assert.equal(encode(decode(bytes, bytes.length), bytes.length).length, bytes.length);
});

test("bad error offsets, length prefixes and missing terminators are rejected", () => {
  for (const offset of [8, 24, 28, 32, 40, 76, 92]) {
    const bytes = read("error");
    bytes.fill(255, offset, offset + 4);
    assert.throws(() => decode(bytes), /invalid frame/, String(offset));
  }
});
