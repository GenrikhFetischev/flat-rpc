import { ByteBuffer } from "flatbuffers";
import { Drawing } from "./dist/scalars/scalars.js";
import assert from "node:assert/strict";
import { spawnSync } from "node:child_process";
import { createClient } from "./dist/scalars/rpc.js";

let calls = 0;
const { echo } = createClient(async (route, input) => {
  assert.ok(["scalars.Echo.RoundTrip", "scalars.Echo.Draw"].includes(route));
  calls++;
  const result = spawnSync("./target/debug/examples/scalars", [route], { input });
  assert.equal(result.status, 0, result.stderr.toString());
  return result.stdout;
});
const required = { label: "", data: new Uint8Array() };
const defaults = { ...required, comment: null, enabled: true, small: 0, octet: 0,
  signedShort: 0, unsignedShort: 0, count: 7, size: 0, signed: 0n, unsigned: 0n,
  optionalCount: null, ratio: 0, precise: 0, optionalSigned: null, optionalFlag: null,
  sequence: 9007199254740993n, extra: null };
assert.deepEqual(await echo.roundTrip(required), defaults);
assert.deepEqual(await echo.roundTrip(defaults), defaults);
for (const sample of [
  { ...defaults, label: "α", comment: "", enabled: false, small: -128, octet: 255,
    signedShort: -32768, unsignedShort: 65535, count: -2147483648, size: 4294967295,
    signed: -(1n << 63n), unsigned: (1n << 64n) - 1n, optionalCount: 0, optionalSigned: 0n, optionalFlag: false,
    ratio: Math.fround(3.4028234663852886e38), precise: Number.MAX_VALUE,
    data: Uint8Array.of(9, 0, 128, 255, 1).subarray(1, 4) },
  { ...defaults, signed: (1n << 63n) - 1n, count: 2147483647, small: 127,
    signedShort: 32767, extra: Uint8Array.of(42), sequence: 0n, ratio: -Math.fround(3.4028234663852886e38), precise: -Number.MAX_VALUE },
  { ...defaults, extra: new Uint8Array(), count: 0, signed: -9007199254740993n, unsigned: 9007199254740993n },
]) assert.deepEqual(await echo.roundTrip(sample), sample);

const sent = calls;
await assert.rejects(echo.roundTrip({ label: "" }), TypeError);
await assert.rejects(echo.roundTrip({ data: new Uint8Array() }), TypeError);
for (const fields of [
  { small: -129 }, { small: 128 }, { octet: -1 }, { octet: 256 },
  { signedShort: -32769 }, { signedShort: 32768 }, { unsignedShort: 65536 }, { unsignedShort: -1 },
  { count: -2147483649 }, { count: 2147483648 }, { size: 4294967296 }, { size: -1 },
  { signed: -(1n << 63n) - 1n }, { signed: 1n << 63n },
  { unsigned: -1n }, { unsigned: 1n << 64n }, { count: 1.5 },
  { optionalCount: NaN }, { ratio: 3.5e38 }, { precise: Infinity },
]) {
  await assert.rejects(echo.roundTrip({ ...required, ...fields }), RangeError);
}
for (const fields of [
  { label: null }, { label: undefined }, { data: undefined }, { data: null }, { data: [256] },
  { signed: 9007199254740992 }, { unsigned: "1" }, { enabled: 1 },
  { comment: 123 }, { count: null },
]) {
  await assert.rejects(echo.roundTrip({ ...required, ...fields }), TypeError);
}
assert.equal(calls, sent);
console.log("Scalar and byte round trips passed");

const empty = { color: 3, origin: null, caption: null, shape: null, points: null,
  labels: null, tags: null, sizes: null, colors: null, line: null, ids: null, flags: null, children: null };
assert.deepEqual(await echo.draw({}), empty);
assert.deepEqual(await echo.draw({ ...empty, points: [], labels: [], tags: [], sizes: [], colors: [] }),
  { ...empty, points: [], labels: [], tags: [], sizes: [], colors: [] });
const origin = { x: -123, y: 456 };
const caption = { message: "one" };
for (const shape of [null, { type: "Text", value: caption }, { type: "Dot", value: { point: origin } }]) {
  const request = { children: null, line: { start: origin, end: { x: 4, y: 6 } }, ids: [0n, 9007199254740993n], flags: [true, false],
    color: 0, origin, caption, shape, points: [origin, { x: 7, y: -3 }],
    labels: [caption, { message: "two" }], tags: ["", "α"], sizes: [1, -2], colors: [3, 0] };
  assert.deepEqual(await echo.draw(request), request);
}
const before = calls;
for (const invalid of [{ shape: { type: "Unknown", value: {} } }, { origin: { x: 0 } },
  { color: 2 }, { colors: [0, 1] }, { sizes: [2 ** 31] }, { labels: [null] }]) {
  await assert.rejects(echo.draw(invalid));
}
assert.equal(calls, before);

// A corrupt length must fail before allocating the returned array.
const corrupt = createClient(async (_, bytes) => {
  const view = Drawing.getRootAsDrawing(new ByteBuffer(bytes)).sizesArray();
  new DataView(view.buffer).setUint32(view.byteOffset - 4, bytes.length + 1, true);
  return bytes;
});
await assert.rejects(corrupt.echo.draw({ sizes: [1] }), { code: "InvalidResponse" });
console.log("Compound round trips passed");
