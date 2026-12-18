import test from "node:test";
import assert from "node:assert/strict";
import { once } from "node:events";
import { createServer as httpServer } from "node:http";
import WebSocket from "ws";
import { createServer } from "flat-rpc/server";
import { createNodeServer, createUpgradeHandler } from "flat-rpc/node";
import { encode, decode } from "flat-rpc/wire";

const request = encode({ kind: "request", route: "S.a", id: 1, body: new Uint8Array() });
const service = { name: "S", methods: { a: { route: "S.a", decode: x => x, encode: x => x } } };
async function listen(t, rpc, options = {}, existing = false) {
  const policy = { origins: ["https://example.org"], allowMissingOrigin: true, ...options };
  const host = existing ? httpServer().on("upgrade", createUpgradeHandler(rpc, policy))
    : createNodeServer(rpc, policy);
  host.listen(0, "127.0.0.1");
  await once(host, "listening");
  t.after(async () => {
    host.close();
    await rpc.shutdown();
  });
  return async options => {
    const socket = new WebSocket("ws://127.0.0.1:" + host.address().port, options);
    await once(socket, "open");
    return socket;
  };
}

test("standalone listener passes authenticated state to handlers", async t => {
  const rpc = createServer().register(service, { a: (_, ctx) => Uint8Array.of(ctx.state) });
  const open = await listen(t, rpc, { authenticate: async req => req.headers.authorization === "token" ? 42 : null });
  const socket = await open({ origin: "https://example.org", headers: { authorization: "token" } });
  socket.send(request);
  assert.equal(decode((await once(socket, "message"))[0]).body[0], 42);
});

test("HTTP upgrades check origins before authentication and reject before session creation", async t => {
  let checks = 0, connectionsOpened = 0;
  const rpc = createServer({ onConnect() { connectionsOpened++; } });
  const open = await listen(t, rpc, {
    allowMissingOrigin: false,
    async authenticate() { checks++; return null; },
  }, true);
  await assert.rejects(open(), /403/);
  await assert.rejects(open({ origin: "https://example.org.invalid" }), /403/);
  assert.equal(checks, 0);
  await assert.rejects(open({ origin: "https://example.org" }), /401/);
  assert.equal(checks, 1);
  assert.equal(connectionsOpened, 0);
});

test("HTTP upgrades drop an unanswered heartbeat while another peer continues", async t => {
  const rpc = createServer().register(service, { a: x => x });
  const open = await listen(t, rpc, { heartbeatMs: 100 }, true);
  const healthy = await open();
  const silent = await open({ autoPong: false });
  await once(silent, "ping");
  await once(silent, "close");
  healthy.send(request);
  assert.equal(decode((await once(healthy, "message"))[0]).kind, "success");
});

test("a paused reader keeps reply bytes charged until write completion", async t => {
  const size = 900000;
  const rpc = createServer({ maxBufferedBytes: 2 * size + 16 })
    .register(service, { a: () => new Uint8Array(size) });
  const open = await listen(t, rpc);
  const socket = await open();
  socket.pause();
  for (let id = 1; id <= 32 && !rpc.stats().bufferedBytes; id++) {
    socket.send(encode({ kind: "request", route: "S.a", id, body: new Uint8Array() }));
    while (rpc.stats().completed < id) await new Promise(resolve => setImmediate(resolve));
    await new Promise(resolve => setTimeout(resolve, 5));
  }
  assert.equal(rpc.stats().bufferedBytes, size + 8);
  socket.terminate();
});

test("an authentication deadline rejects the upgrade without opening a session", async t => {
  const rpc = createServer();
  const open = await listen(t, rpc, {
    authenticationTimeoutMs: 20,
    maxPendingAuthentications: 1,
    authenticate: () => new Promise(() => {}),
  });
  await assert.rejects(open(), /401/);
  await assert.rejects(open(), /503/);
  assert.equal(rpc.stats().connections, 0);
});

test("JavaScript hosts must specify both origin policies", () => {
  const rpc = createServer();
  assert.throws(() => createUpgradeHandler(rpc, { origins: [] }), TypeError);
  assert.throws(() => createUpgradeHandler(rpc, { allowMissingOrigin: true }), TypeError);
});

test("compression needs explicit opt-in and still bounds decoded messages", async t => {
  const rpc = createServer();
  const plain = await (await listen(t, rpc))();
  assert.equal(plain.extensions, "");
  const compressed = await (await listen(t, rpc, { perMessageDeflate: true }, true))();
  assert.equal(compressed.extensions, "permessage-deflate");
  const closed = once(compressed, "close");
  compressed.send(Buffer.alloc((1 << 20) + 1), { compress: true });
  assert.equal((await closed)[0], 1009);
});

test("the pending ws write is charged once against the reply budget", async t => {
  const size = 1024;
  const second = Promise.withResolvers();
  const rpc = createServer({
    maxBufferedBytes: 2 * (size + 8),
    onCallEvent({ id, phase }) { if (id === 2) second.resolve(phase); },
  })
    .register(service, { a: () => new Uint8Array(size) });
  const socket = await (await listen(t, rpc))();
  const send = WebSocket.prototype.send;
  const first = Promise.withResolvers();
  let blocked = true;
  t.mock.method(WebSocket.prototype, "send", function (bytes, callback) {
    if (this === socket || !blocked) return send.call(this, bytes, callback);
    blocked = false;
    Object.defineProperty(this, "bufferedAmount", { configurable: true, value: bytes.length });
    first.resolve(() => {
      delete this.bufferedAmount;
      send.call(this, bytes, callback);
    });
  });
  socket.send(request);
  const release = await first.promise;
  socket.send(encode({ kind: "request", route: "S.a", id: 2, body: new Uint8Array() }));
  const phase = await second.promise;
  release();
  assert.equal(phase, "completed");
});
