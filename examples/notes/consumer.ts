import { createClient as scalarClient } from "./generated/scalars/rpc.js";
import { createClient, createArchiveClient, type Unary } from "./generated/services/rpc.js";
import { createClient as createNotes } from "./generated/rpc.js";

export async function consume(call: Unary, signal: AbortSignal) {
  const client = createClient(call, [next => (route, bytes, options) => next(route, bytes, options)]);
  const note = await client.notes.get({ key: "hello" }, { signal });
  const text: string | null = note.text;
  const result = await client.safe.archive.get({ key: null }, { timeoutMs: 200 });
  if (result.ok) return result.value.text;
  if (result.error instanceof Error) console.log(result.error.message);
  await createArchiveClient(call).get({});
  await createNotes(call).notes.exists({ key: "hello" });
  // @ts-expect-error FlatBuffers methods are private to the adapter.
  note.pack();
  // @ts-expect-error Keys must be strings or null.
  await client.notes.get({ key: 42 });
  return text;
}

export async function nested(call: Unary) {
  const notes = createClient(call).notes;
  // @ts-expect-error Scope requires a label.
  await notes.preview({ scope: {} });
  return notes.preview({ scope: { label: "team" } });
}


export async function scalars(call: Unary) {
  const echo = scalarClient(call).echo;
  const input = { label: "", data: new Uint8Array() };
  const result = await echo.roundTrip({ ...input, unsigned: 9007199254740993n, extra: null });
  const label: string = result.label;
  const data: Uint8Array = result.data;
  const extra: Uint8Array | null = result.extra;
  const signed: bigint = result.signed;
  const optional: number | null = result.optionalCount;
  // @ts-expect-error Required bytes cannot be omitted.
  await echo.roundTrip({ label });
  // @ts-expect-error Byte vectors accept Uint8Array.
  await echo.roundTrip({ label, data: [1, 2] });
  // @ts-expect-error A number would lose precision.
  await echo.roundTrip({ ...input, signed: 123 });
  return { label, data, signed, optional, extra };
}

export async function drawing(call: Unary) {
  const echo = scalarClient(call).echo;
  const { shape } = await echo.draw({ shape: { type: "Dot", value: { point: { x: 1, y: 2 } } } });
  // @ts-expect-error A Text variant needs a message.
  await echo.draw({ shape: { type: "Text", value: { point: { x: 1, y: 2 } } } });
  // @ts-expect-error Inline structs require both coordinates.
  await echo.draw({ origin: { x: 1 } });
  return shape?.type === "Text" ? shape.value.message : shape?.value.point.x;
}
