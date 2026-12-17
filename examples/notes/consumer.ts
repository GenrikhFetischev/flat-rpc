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
