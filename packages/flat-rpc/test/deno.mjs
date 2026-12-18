import cases from "../../../protocol/fixtures/cases.json" with { type: "json" };
import assert from "node:assert/strict";
import { createServer } from "flat-rpc/server";
import { createUpgradeHandler } from "flat-rpc/deno";
import { encode, decode } from "flat-rpc/wire";

const policy = { origins: ["https://example.org"], allowMissingOrigin: true };
const request = id => encode({ kind: "request", route: "S.a", id, body: new Uint8Array() });
const service = { name: "S", methods: { a: { route: "S.a", decode: x => x, encode: x => x } } };
const event = (socket, name) => new Promise(resolve => socket.addEventListener(name, resolve, { once: true }));

async function listen(rpc, options = {}) {
  const host = Deno.serve({ hostname: "127.0.0.1", port: 0, onListen() {} },
    createUpgradeHandler(rpc, { ...policy, ...options }));
  const url = "ws://127.0.0.1:" + host.addr.port;
  return {
    async open() {
      const socket = new WebSocket(url);
      socket.binaryType = "arraybuffer";
      await Promise.race([event(socket, "open"), event(socket, "error").then(() => assert.fail("upgrade"))]);
      return socket;
    },
    async [Symbol.asyncDispose]() {
      await rpc.shutdown();
      await host.shutdown();
    },
  };
}

Deno.test("native upgrade passes authenticated state to handlers", async () => {
  const rpc = createServer().register(service, { a: (_, ctx) => Uint8Array.of(ctx.state) });
  await using host = await listen(rpc, { authenticate: async req => req.method === "GET" ? 42 : null });
  const socket = await host.open();
  socket.send(request(1));
  assert.equal(decode(new Uint8Array((await event(socket, "message")).data)).body[0], 42);
  socket.close();
  await event(socket, "close");
});

Deno.test("origins precede bounded authentication and denied requests never connect", async () => {
  const rpc = createServer();
  assert.throws(() => createUpgradeHandler(rpc, { origins: [] }), TypeError);
  const check = createUpgradeHandler(rpc, {
    ...policy, allowMissingOrigin: false, maxPendingAuthentications: 1, authenticationTimeoutMs: 20,
    authenticate: req => req.headers.has("authorization") ? new Promise(() => {}) : null,
  });
  const status = async headers => (await check(new Request("http://localhost", { headers }))).status;
  const valid = { upgrade: "websocket", origin: policy.origins[0] };
  assert.equal(await status({}), 400);
  assert.equal(await status({ upgrade: "websocket" }), 403);
  assert.equal(await status({ ...valid, origin: "https://evil.org" }), 403);
  assert.equal(await status(valid), 401);
  assert.equal(await status({ ...valid, authorization: "pending" }), 401);
  assert.equal(await status(valid), 503);
  assert.equal(rpc.stats().connections, 0);
});

Deno.test("host backlog reduces the reply budget", async () => {
  const rpc = createServer({ maxBufferedBytes: 1024 }).register(service, { a: () => new Uint8Array(900) });
  await using host = await listen(rpc);
  const socket = await host.open();
  const descriptor = Object.getOwnPropertyDescriptor(WebSocket.prototype, "bufferedAmount");
  try {
    Object.defineProperty(WebSocket.prototype, "bufferedAmount", { configurable: true, get: () => 256 });
    socket.send(request(1));
    assert.equal(decode(new Uint8Array((await event(socket, "message")).data)).kind, "error");
  } finally {
    Object.defineProperty(WebSocket.prototype, "bufferedAmount", descriptor);
    socket.close();
    await event(socket, "close");
  }
});

Deno.test("decoded binary boundaries and text close only the offending session", async () => {
  const [limit, oversized] = cases.boundaries.find(x => x.field === "frame").sizes;
  let calls = 0;
  const rpc = createServer().register(service, { a: () => { calls++; return new Uint8Array(); } });
  await using host = await listen(rpc);
  const socket = await host.open();
  const bytes = new Uint8Array(oversized);
  bytes.set(request(1));
  socket.send(bytes.subarray(0, limit));
  await event(socket, "message");
  bytes.set(request(2));
  socket.send(bytes);
  await event(socket, "close");
  const other = await host.open();
  other.send("text");
  assert.equal((await event(other, "close")).code, 4003);
  assert.equal(calls, 1);
  assert.equal(rpc.stats().connections, 0);
});

Deno.test("shared request sequences admit in order and reply concurrently", async () => {
  for (const { ids, accepted } of cases.requests) {
    const seen = [];
    const gate = Promise.withResolvers();
    const rpc = createServer().register(service, {
      async a(body, { id }) {
        seen.push(id);
        if (id === ids[0]) await gate.promise;
        return body;
      },
    });
    await using host = await listen(rpc);
    const socket = await host.open();
    const replies = [];
    socket.onmessage = ({ data }) => {
      replies.push(decode(new Uint8Array(data)).id);
      if (replies.length === accepted - 1) gate.resolve();
      if (replies.length === accepted) socket.close();
    };
    for (const id of ids) socket.send(request(id));
    await event(socket, "close");
    gate.resolve();
    assert.deepEqual(seen, ids.slice(0, accepted));
    if (accepted === ids.length) assert.deepEqual(replies, [...ids.slice(1), ids[0]]);
  }
});

Deno.test("one early request waits for the connection hook", async () => {
  const started = Promise.withResolvers(), gate = Promise.withResolvers();
  let initialized = false;
  const rpc = createServer({
    async onConnect() {
      started.resolve();
      await gate.promise;
      initialized = true;
    },
  }).register(service, { a: () => Uint8Array.of(Number(initialized)) });
  await using host = await listen(rpc, { idleTimeout: 0 });
  const socket = await host.open();
  await started.promise;
  const response = Promise.race([event(socket, "message"), event(socket, "close")]);
  socket.send(request(1));
  await new Promise(resolve => setTimeout(resolve, 0));
  gate.resolve();
  const result = await response;
  assert.equal(result.type, "message");
  assert.equal(decode(new Uint8Array(result.data)).body[0], 1);
  socket.close();
  await event(socket, "close");
});

Deno.test("a second early request closes the session without dispatch", async () => {
  let calls = 0;
  const rpc = createServer({ onConnect: () => new Promise(() => {}) })
    .register(service, { a: x => { calls++; return x; } });
  await using host = await listen(rpc);
  const socket = await host.open();
  socket.send(request(1));
  socket.send(request(2));
  await event(socket, "close");
  assert.equal(calls, 0);
  assert.equal(rpc.stats().connections, 0);
});

Deno.test("idle timeout accepts zero and rejects invalid seconds", () => {
  const rpc = createServer();
  for (const idleTimeout of [-1, 0.5, Infinity, NaN, Number.MAX_SAFE_INTEGER]) {
    assert.throws(() => createUpgradeHandler(rpc, { ...policy, idleTimeout }), RangeError);
  }
  createUpgradeHandler(rpc, { ...policy, idleTimeout: 0 });
});
