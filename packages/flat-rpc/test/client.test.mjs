import { test } from "node:test";
import assert from "node:assert/strict";
import { getEventListeners } from "node:events";
import { readFileSync } from "node:fs";
import { createConnection, RpcError } from "../dist/client.js";
import { encode, decode } from "../dist/wire.js";

const get = "notes.Notes.Get";
const key = Uint8Array.of(42);
const reply = (id, value) => encode({ kind: "success", id, body: Uint8Array.of(value) });

function setup(options) {
  const sent = [];
  const transport = {
    bufferedAmount: 0,
    closes: 0,
    send(bytes) { sent.push(decode(bytes)); },
    close() { this.closes++; },
  };
  return { ...createConnection(transport, options), transport, sent };
}

test("all services share one ID sequence and settle in reply order", async () => {
  const { call, receive, sent } = setup();
  const calls = [call(get, key), call(get, key), call("notes.Notes.Exists", key)];
  assert.deepEqual(sent.map(f => [f.id, f.route]), [[1,get],[2,get],[3,"notes.Notes.Exists"]]);
  receive(reply(3, 30));
  receive(reply(2, 20));
  receive(reply(2, 99));
  receive(reply(1, 10));
  assert.deepEqual((await Promise.all(calls)).map(b => b[0]), [10,20,30]);
});

const fails = (promise, code, props = {}) =>
  assert.rejects(promise, { name: "RpcError", code, ...props });

test("abort, timeout and success release capacity and listeners before settlement", async t => {
  t.mock.timers.enable({ apis: ["setTimeout"] });
  const clear = t.mock.method(globalThis, "clearTimeout");
  const { call, receive, sent } = setup({ maxPending: 1, timeoutMs: 20 });
  const controller = new AbortController();
  const { signal } = controller;
  const first = call(get, key, {signal});
  await fails(call(get, key), "Capacity");
  controller.abort();
  await fails(first, "Aborted");
  await fails(call(get, key, {signal}), "Aborted");
  receive(reply(1, 0));

  const live = new AbortController().signal;
  const second = call(get, key, { signal: live, timeoutMs: 5 });
  t.mock.timers.tick(5);
  await fails(second, "Timeout");
  const third = call(get, key, {signal: live});
  receive(reply(2, 0));
  t.mock.timers.tick(19);
  receive(reply(3, 7));
  assert.equal((await third)[0], 7);
  t.mock.timers.tick(100);
  assert.equal(getEventListeners(live, "abort").length, 0);
  assert.equal(getEventListeners(signal, "abort").length, 0);
  assert.equal(clear.mock.callCount(), 3);
  assert.equal(sent.length, 3);
});

test("reject invalid deadlines and enforce the encoded byte budget before sending", async () => {
  const { call, transport, sent, receive } = setup({ maxBufferedBytes: 25 });
  for (const timeoutMs of [0, -1, 1.5, 2147483648, NaN]) {
    await fails(call(get, key, {timeoutMs}), "InvalidTimeout");
  }
  transport.bufferedAmount = 1;
  await fails(call(get, key), "Capacity");
  transport.bufferedAmount = 0;
  const last = call(get, key);
  assert.equal(sent[0].id, 1);
  receive(reply(1, 2));
  await last;
});

test("failed sends clean up once, even when a synchronous reply wins", async () => {
  const { call, receive, transport } = setup({maxPending: 1});
  const signal = new AbortController().signal;
  transport.send = () => { throw new Error("transport failed"); };
  await fails(call(get, key, {signal}), "Disconnected");
  transport.send = async () => { throw new Error("transport failed"); };
  await fails(call(get, key, {signal}), "Disconnected");
  transport.send = () => {
    receive(reply(3, 5));
    return Promise.reject(new Error("late rejection"));
  };
  assert.equal((await call(get, key, {signal}))[0], 5);
  assert.equal(getEventListeners(signal, "abort").length, 0);
});

test("disconnect distinguishes outstanding writes from unsent calls and never replays", async () => {
  const { call, disconnected, sent, receive } = setup();
  const calls = [call(get, key), call(get, key)];
  disconnected();
  for (const p of calls) await fails(p, "Disconnected", { outcomeUnknown: true });
  await fails(call(get, key), "Disconnected", { outcomeUnknown: false });
  assert.equal(sent.length, 2);
  const fresh = setup();
  const current = fresh.call(get, key);
  receive(reply(1, 0));
  fresh.receive(reply(1, 9));
  assert.equal((await current)[0], 9);
});

test("a future ID, wrong direction or invalid frame terminates the connection", async () => {
  for (const bytes of [reply(2, 0), readFileSync(new URL("../../../protocol/fixtures/get.bin", import.meta.url)), new Uint8Array()]) {
    const { call, receive, transport } = setup();
    const p = call(get, key);
    receive(bytes);
    receive(bytes);
    await fails(p, "Protocol");
    assert.equal(transport.closes, 1);
    await fails(call(get, key), "Disconnected");
  }
});

test("exhausted IDs drain before closing without wraparound", async () => {
  const { call, receive, transport } = setup({ firstId: 0xfffffffe });
  const a = call(get, key);
  const b = call(get, key);
  await fails(call(get, key), "IdExhausted");
  receive(reply(0xffffffff, 2));
  await b;
  assert.equal(transport.closes, 0);
  receive(reply(0xfffffffe, 1));
  await a;
  assert.equal(transport.closes, 1);
});

test("remote errors preserve metadata and only reject the matching call", async () => {
  const { call, receive } = setup({firstId: 3});
  const bytes = readFileSync(new URL("../../../protocol/fixtures/error.bin", import.meta.url));
  const failed = call(get, key);
  const ok = call(get, key);
  receive(bytes);
  receive(reply(4, 17));
  await assert.rejects(failed, error => {
    assert.ok(error instanceof RpcError);
    assert.equal(error.code, "Application");
    assert.equal(error.remoteCode, 1000);
    assert.equal(error.message, "missing note");
    assert.equal(error.details.length, 32);
    return true;
  });
  assert.equal((await ok)[0], 17);
});

test("explicit close cleans every pending call and is idempotent", async t => {
  t.mock.timers.enable({ apis: ["setTimeout"] });
  const clear = t.mock.method(globalThis, "clearTimeout");
  const { call, close, transport } = setup();
  const controller = new AbortController();
  const calls = [call(get, key, { signal: controller.signal }), call(get, key, { signal: controller.signal })];
  close();
  close();
  controller.abort();
  t.mock.timers.tick(10001);
  for (const p of calls) await fails(p, "Disconnected", { outcomeUnknown: true });
  assert.equal(transport.closes, 1);
  assert.equal(clear.mock.callCount(), 2);
  assert.equal(getEventListeners(controller.signal, "abort").length, 0);
});

test("unknown remote codes survive without being mistaken for local errors", async () => {
  const { call, receive } = setup({ firstId: 3 });
  const bytes = readFileSync(new URL("../../../protocol/fixtures/error.bin", import.meta.url));
  bytes.writeUInt16LE(999, 38);
  const p = call(get, key);
  receive(bytes);
  await fails(p, "RemoteUnknown", { remoteCode: 999 });
});

test("opt-in events pair admitted calls without exposing payloads", async () => {
  const events = [];
  const c = setup({ onCallEvent(event) { events.push(event); throw Error("observer"); } });
  const a = c.call(get, key);
  const b = c.call(get, key);
  c.receive(reply(2, 99));
  c.receive(reply(2, 98));
  c.close();
  await fails(a, "Disconnected");
  assert.deepEqual(await b, Uint8Array.of(99));
  assert.deepEqual(events, [
    { phase: "request", id: 1 }, { phase: "request", id: 2 },
    { phase: "response", id: 2 }, { phase: "error", id: 1, code: "Disconnected" },
  ]);
});

test("default connections schedule no observer work", async t => {
  const queued = t.mock.method(globalThis, "queueMicrotask");
  const c = setup();
  const result = c.call(get, key);
  c.receive(reply(1, 23));
  await result;
  assert.equal(queued.mock.callCount(), 0);
});

test("pendingCount reports live entries after settlement and shutdown", async () => {
  const c = createConnection({ bufferedAmount: 0, send() {}, close() {} });
  const a = c.call(get, key);
  const b = c.call(get, key);
  assert.equal(c.pendingCount, 2);
  c.receive(reply(2, 1));
  assert.equal(c.pendingCount, 1);
  c.close();
  await fails(a, "Disconnected");
  await b;
  assert.equal(c.pendingCount, 0);
});
