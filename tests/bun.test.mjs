import { test, expect } from "bun:test";
import { createBunAdapter } from "flat-rpc/bun";
import { createServer } from "flat-rpc/server";
import { encode, decode } from "flat-rpc/wire";

const options = { origins: ["https://example.org"], allowMissingOrigin: false };
const request = origin => new Request("http://localhost/", {
  headers: origin ? { Origin: origin } : {},
});

test("rejects missing and disallowed origins before authentication and denied identities before upgrade", async () => {
  let checks = 0, upgrades = 0;
  const adapter = createBunAdapter(createServer(), {
    ...options, authenticate() { checks++; return null; },
  });
  const host = { upgrade() { upgrades++; return true; } };
  for (const origin of [undefined, "https://evil.org", ...options.origins]) {
    expect((await adapter.fetch(request(origin), host)).status).toBe(403);
  }
  expect(checks).toBe(1);
  expect(upgrades).toBe(0);
});

test("dropped writes disconnect and clean up exactly once", async () => {
  const done = Promise.withResolvers();
  let closed = 0, disconnected = 0;
  const server = createServer({ onDisconnect() { disconnected++; done.resolve(); } });
  const { websocket } = createBunAdapter(server, options);
  const socket = { data: {}, send() { return 0; }, close() { closed++; } };
  websocket.open(socket);
  websocket.message(socket, frame(1));
  await done.promise;
  expect(closed).toBe(1);
  websocket.close(socket);
  expect(disconnected).toBe(1);
  expect(server.stats().bufferedBytes).toBe(0);
});

const frame = id => encode({ kind: "request", route: "S.a", id, body: new Uint8Array() });

test("drain releases the next reply without repeating the accepted frame", async () => {
  // Each unknown-method reply is 52 bytes.
  const server = createServer({ maxBufferedBytes: 104 });
  const { websocket } = createBunAdapter(server, options);
  const sent = [];
  const first = Promise.withResolvers(), second = Promise.withResolvers();
  const socket = {
    data: {},
    getBufferedAmount() { return sent.at(-1)?.length ?? 0; },
    send(bytes) {
      sent.push(bytes);
      first.resolve();
      if (sent.length === 2) second.resolve();
      return -1;
    },
    close() { second.resolve(); },
  };
  websocket.open(socket);
  websocket.message(socket, frame(1));
  await first.promise;
  websocket.message(socket, frame(2));
  await new Promise(setImmediate);
  expect(server.stats().bufferedBytes).toBe(104);
  expect(sent.length).toBe(1);
  websocket.drain(socket);
  await second.promise;
  expect(sent.map(bytes => decode(bytes).id)).toEqual([1, 2]);
  websocket.close(socket);
  websocket.drain(socket);
  expect(server.stats().bufferedBytes).toBe(0);
  expect(server.stats().connections).toBe(0);
});

import { connectWebSocket } from "flat-rpc/websocket";
import { execFileSync } from "node:child_process";

test("one Bun handler serves Notes with independent connection identities", async () => {
  execFileSync("target/debug/flat-rpc", [
    "generate", "examples/notes/schema.fbs", "--ts", "target/bun-notes",
    "--ts-role", "both", "--offline",
  ]);
  const { createClient, NotesService } = await import("../target/bun-notes/rpc.ts");
  const server = createServer().register(NotesService, {
    get({ key }, { state }) { return { text: state + ":" + key }; },
    exists() { return { exists: true }; },
  });
  const adapter = createBunAdapter(server, {
    origins: [], allowMissingOrigin: true,
    authenticate: async request => new URL(request.url).pathname.slice(1),
  });
  const host = Bun.serve({ hostname: "127.0.0.1", port: 0, ...adapter });
  try {
    const replies = await Promise.all(["a", "b"].map(async user => {
      const connection = await connectWebSocket(`ws://127.0.0.1:${host.port}/${user}`);
      try {
        return (await createClient(connection.call).notes.get({ key: "sample" })).text;
      } finally {
        connection.close();
      }
    }));
    expect(replies).toEqual(["a:sample", "b:sample"]);
  } finally {
    await server.shutdown();
    host.stop(true);
  }
  expect(server.stats().connections).toBe(0);
});

test("the first request waits for the connection hook", async () => {
  const ready = Promise.withResolvers(), sent = Promise.withResolvers();
  const server = createServer({ onConnect: () => ready.promise });
  const { websocket } = createBunAdapter(server, options);
  const socket = {
    data: {},
    send(bytes) { sent.resolve(decode(bytes).id); return bytes.length; },
    close() { sent.resolve(null); },
  };
  websocket.open(socket);
  websocket.message(socket, frame(1));
  ready.resolve();
  expect(await sent.promise).toBe(1);
  websocket.close(socket);
});

test("opt-in compression still limits decoded frames", () => {
  const server = createServer({ maxFrameBytes: 16 });
  expect(createBunAdapter(server, options).websocket.perMessageDeflate).toBe(false);
  const { websocket } = createBunAdapter(server, { ...options, perMessageDeflate: true });
  expect(websocket.perMessageDeflate).toBe(true);
  const socket = { data: {}, close() {} };
  websocket.open(socket);
  websocket.message(socket, new Uint8Array(websocket.maxPayloadLength + 1));
  expect(server.stats().connections).toBe(0);
});
