import test from "node:test";
import assert from "node:assert/strict";
import { ApplicationError, createServer } from "flat-rpc/server";
import { connectInMemory } from "flat-rpc/testing";
import { encode, decode } from "flat-rpc/wire";

const body = new Uint8Array();
const method = route => ({ route, decode: x => x, encode: x => x });
const service = { name: "S", methods: { a: method("S.a"), b: method("S.b") } };
const request = id => encode({ kind: "request", id, route: "S.a", body });
const overloaded = { code: "Overloaded" };

test("admission checks method, connection and instance before invocation", async () => {
  const gate = Promise.withResolvers();
  let calls = 0;
  const wait = () => { calls++; return gate.promise; };
  const server = createServer({ maxConnections: 2, maxHandlers: 1, maxActiveCalls: 2 })
    .register(service, { a: wait, b: wait }, { methods: { a: { maxHandlers: 1 } } });
  const x = connectInMemory(server), y = connectInMemory(server);
  assert.throws(() => connectInMemory(server));
  const first = x.call("S.a", body);
  await assert.rejects(y.call("S.a", body), overloaded);
  await assert.rejects(x.call("S.b", body), overloaded);
  const second = y.call("S.b", body);
  assert.equal(calls, 2);
  gate.resolve(body);
  await Promise.all([first, second]);
  assert.equal(server.stats().completed, 2);
  assert.equal(server.stats().rejected, 2);
  assert.throws(() => createServer({ maxHandlers: 0 }), RangeError);
});
test("deadline aborts once and ignored cancellation stays charged across disconnect", async t => {
  t.mock.timers.enable({ apis: ["Date", "setTimeout"] });
  const gate = Promise.withResolvers(), events = [];
  let context;
  const server = createServer({ maxActiveCalls: 1, onCallEvent(e) { events.push(e.phase); throw Error(); } })
    .register(service, { a(_, ctx) { context = ctx; return gate.promise; }, b: x => x },
      { methods: { a: { timeoutMs: 10 } } });
  const x = connectInMemory(server), y = connectInMemory(server);
  const call = x.call("S.a", body);
  assert.equal(context.deadline, Date.now() + 10);
  t.mock.timers.tick(10);
  await assert.rejects(call, { code: "Internal" });
  assert(context.signal.aborted);
  x.close();
  await assert.rejects(y.call("S.b", body), overloaded);
  assert.equal(server.stats().activeCalls, 1);
  gate.reject(Error("private"));
  await new Promise(setImmediate);
  assert.equal(server.stats().timedOut, 1);
  assert(events.includes("lateSettlement"));
  await y.call("S.b", body);
});
test("hooks gate admission and cleanup runs once on disconnect", async () => {
  const gate = Promise.withResolvers();
  let closed = 0, signal;
  const server = createServer({ onConnect: () => gate.promise, onDisconnect() { closed++; throw Error(); } })
    .register(service, { a(_, ctx) { signal = ctx.signal; return new Promise(() => {}); }, b: x => x });
  const session = server.connect(() => {});
  await assert.rejects(session(request(1)), /initializing/);
  gate.resolve();
  await session.ready;
  const reply = session(request(2));
  await session.close();
  await session.close();
  await assert.rejects(reply);
  assert(signal.aborted);
  assert.equal(closed, 1);
  assert.equal(server.stats().connections, 0);
});

test("stalled connect hook expires without admission", async t => {
  t.mock.timers.enable({ apis: ["setTimeout"] });
  const server = createServer({ hookTimeoutMs: 5, onConnect: () => new Promise(() => {}) });
  const session = server.connect(() => {});
  t.mock.timers.tick(5);
  await assert.rejects(session.ready);
  assert.equal(server.stats().connections, 0);
});
test("slow writes are serialized and overflow closes the connection", async () => {
  const gate = Promise.withResolvers(), sent = [];
  const server = createServer({ maxBufferedBytes: 16 }).register(service, { a: x => x, b: x => x });
  const session = server.connect(() => {}, {}, {
    send(bytes) { sent.push(decode(bytes).id); return gate.promise; },
    close() {}, bufferedAmount: 0,
  });
  const replies = Promise.allSettled([session(request(1)), session(request(2))]);
  await new Promise(setImmediate);
  assert.deepEqual(sent, [1]);
  assert.equal(server.stats().bufferedBytes, 16);
  await assert.rejects(session(request(3)));
  assert.equal(server.stats().bufferedBytes, 0);
  assert.equal(server.stats().connections, 0);
  gate.resolve();
  await replies;
  assert.deepEqual(sent, [1]);
});
test("shutdown drains replies until grace expires and rejects new work", async () => {
  const gate = Promise.withResolvers();
  const server = createServer().register(service, { a: () => gate.promise, b: x => x });
  const client = connectInMemory(server);
  const first = client.call("S.a", body);
  const stopping = server.shutdown(1000);
  assert.throws(() => connectInMemory(server));
  await assert.rejects(client.call("S.b", body), overloaded);
  gate.resolve(body);
  await first;
  await stopping;
  assert.equal(server.stats().connections, 0);
});

test("shutdown deadline aborts outstanding calls without waiting on uncooperative handlers", async t => {
  t.mock.timers.enable({ apis: ["setTimeout"] });
  let signal;
  const server = createServer().register(service, {
    a(_, ctx) { signal = ctx.signal; return new Promise(() => {}); }, b: x => x,
  });
  const client = connectInMemory(server);
  const disconnected = assert.rejects(client.call("S.a", body), { code: "Disconnected" });
  const stopping = server.shutdown(10);
  t.mock.timers.tick(10);
  await stopping;
  await disconnected;
  assert(signal.aborted);
  assert.equal(server.stats().activeCalls, 1);
});
test("middleware cannot release a still-running handler by dropping next()", async () => {
  const gate = Promise.withResolvers();
  const server = createServer({ maxActiveCalls: 1 })
    .use(async (_, next) => { void next(); })
    .register(service, { a: () => gate.promise, b: x => x });
  const client = connectInMemory(server);
  const first = client.call("S.a", body);
  await new Promise(setImmediate);
  assert.equal(server.stats().activeCalls, 1);
  gate.resolve(body);
  await first;
});
test("protocol errors stop admission even in a synchronous batch", async () => {
  let invoked = false;
  const server = createServer().register(service, { a(x) { invoked = true; return x; }, b: x => x });
  const session = server.connect(() => {});
  await Promise.allSettled([session(body), session(request(1))]);
  assert.equal(invoked, false);
  assert.equal(server.stats().connections, 0);
});

test("stalled observers drop excess notifications and resume after settlement", async () => {
  const gate = Promise.withResolvers();
  let events = 0;
  const server = createServer({ maxPendingEvents: 2, onCallEvent() { events++; return gate.promise; } });
  const session = server.connect(() => {});
  await Promise.all(Array.from({ length: 100 }, (_, i) => session(request(i + 1))));
  assert.equal(events, 2);
  assert.equal(server.stats().droppedEvents, 98);
  gate.resolve();
  await new Promise(setImmediate);
  await session(request(101));
  assert.equal(events, 3);
});

test("middleware may replace a downstream error with a sanitized failure", async () => {
  const server = createServer().use(async (_, next) => {
    try { await next(); } catch { throw new ApplicationError(1001, "safe"); }
  }).register(service, { a() { throw new ApplicationError(1002, "private"); }, b: x => x });
  await assert.rejects(connectInMemory(server).call("S.a", body), { message: "safe", remoteCode: 1001 });
});

test("capacity fallback reports the failure delivered to the caller", async () => {
  const events = [];
  const server = createServer({ maxBufferedBytes: 64, onCallEvent(e) { events.push(e.phase); } })
    .register(service, { a: () => new Uint8Array(128), b: x => x });
  await assert.rejects(connectInMemory(server).call("S.a", body), { code: "Internal" });
  assert.equal(server.stats().completed, 0);
  assert.equal(server.stats().failed, 1);
  assert.deepEqual(events, ["failed"]);
});
