import { Builder } from "flatbuffers";
import { Drawing, Text } from "./dist/scalars/scalars.js";
import assert from "node:assert/strict";
import { spawnSync } from "node:child_process";
import { RpcError } from "flat-rpc";
import { createClient } from "./dist/scalars/rpc.js";
import { createNotesClient } from "./dist/rpc.js";

const sample = { label: "abc", data: Uint8Array.of(1, 2, 3) };
const drawing = { shape: { type: "Text", value: { message: "x" } }, sizes: [1, 2] };

async function capture(method, input) {
  let payload;
  await createClient(async (_, bytes) => payload = bytes).echo[method](input);
  return payload;
}

function mutate(bytes, change) {
  const copy = new Uint8Array(bytes);
  const view = new DataView(copy.buffer);
  const table = view.getUint32(0, true);
  const vt = table - view.getInt32(table, true);
  const field = slot => table + view.getUint16(vt + slot, true);
  const target = slot => field(slot) + view.getUint32(field(slot), true);
  change({ view, vt, field, target });
  return copy;
}

async function rejects(method, input, payload, reason) {
  const client = createClient(async () => payload);
  await assert.rejects(client.echo[method](input),
    e => e instanceof RpcError && e.code === "InvalidResponse" && e.outcomeUnknown, reason);
  const route = method === "draw" ? "scalars.Echo.Draw" : "scalars.Echo.RoundTrip";
  const result = spawnSync("./target/debug/examples/scalars", [route], { input: payload });
  assert.equal(result.status, 2, reason + " " + result.stderr.toString());
}

const draw = await capture("draw", drawing);
await rejects("draw", drawing, mutate(draw, ({view, field}) => view.setUint8(field(10), 99)), "unknown union tag");
await rejects("draw", drawing, mutate(draw, ({view, vt}) => view.setUint16(vt + 12, 0, true)), "missing union table");
await rejects("draw", drawing, mutate(draw, ({view, target}) => view.setUint32(target(20), 0xffffffff, true)), "vector overflow");
const valid = await capture("roundTrip", sample);
for (const [reason, change] of [
  ["missing required string", ({view, vt}) => view.setUint16(vt + 4, 0, true)],
  ["short table", ({view, vt}) => view.setUint16(vt + 2, 4, true)],
  ["bad UTF-8", ({view, target}) => view.setUint8(target(4) + 4, 255)],
  ["missing terminator", ({view, target}) => view.setUint8(target(4) + 7, 42)],
  ["null string offset", ({view, field}) => view.setUint32(field(4), 0, true)],
  ["invalid root", ({view}) => view.setUint32(0, 0xffffffff, true)],
]) await rejects("roundTrip", sample, mutate(valid, change), reason);
await rejects("roundTrip", sample, valid.subarray(0, 10), "truncated table");

// Ordinary FlatBuffers have no nominal type tag. An empty Drawing has the
// same layout as a NoteStatus whose only field has its default value.
const compatible = await capture("draw", {});
assert.deepEqual(await createNotesClient(async () => compatible).exists({}), { exists: false });

// Construct deep and shared graphs directly with the official builder, since
// intentionally over-budget replies cannot pass through capture().
function tree(depth) {
  const builder = new Builder();
  Drawing.startDrawing(builder);
  let child = Drawing.endDrawing(builder);
  for (let i = 1; i < depth; i++) {
    const children = Drawing.createChildrenVector(builder, [child]);
    Drawing.startDrawing(builder);
    Drawing.addChildren(builder, children);
    child = Drawing.endDrawing(builder);
  }
  builder.finish(child);
  return builder.asUint8Array();
}
const boundary = tree(64);
await createClient(async () => boundary).echo.draw({});
await rejects("draw", drawing, tree(65), "depth limit");

const shared = new Builder();
const message = shared.createString("x".repeat(100000));
const text = Text.createText(shared, message);
const labels = Drawing.createLabelsVector(shared, Array(100).fill(text));
Drawing.startDrawing(shared);
Drawing.addLabels(shared, labels);
shared.finish(Drawing.endDrawing(shared));
await rejects("draw", drawing, shared.asUint8Array(), "expanded size limit");

// Seeded round-trip property and mutation regression corpus. Accept a mutation
// only if it still describes a readable value. No raw decoder errors may leak.
let state = 0xc0ffee;
function random() {
  state = (Math.imul(state, 1664525) + 1013904223) >>> 0;
  return state;
}
let reply;
const echo = createClient(async (_, request) => reply ?? request).echo;
for (let i = 0; i < 256; i++) {
  const data = Uint8Array.from({ length: random() % 128 }, () => random() >>> 24);
  const input = { label: String(random()), count: random() | 0, data };
  const actual = await echo.roundTrip(input);
  assert.deepEqual(actual.data, input.data);
  assert.equal(actual.count, input.count);
  assert.equal(actual.label, input.label);
}
for (const [method, source, input] of [["draw", draw, drawing], ["roundTrip", valid, sample]]) {
  for (let i = 0; i < source.length + 1024; i++) {
    reply = new Uint8Array(source);
    if (i < source.length) reply = reply.subarray(0, i);
    else reply[random() % source.length] ^= 1 << (random() >>> 29);
    try {
      await echo[method](input);
    } catch (error) {
      assert.ok(error instanceof RpcError && error.code === "InvalidResponse", "seed " + state);
    }
  }
}
console.log("Payload verification corpus passed");
