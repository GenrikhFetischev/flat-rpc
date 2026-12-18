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
  let closed = 0, disconnected = 0;
  const server = createServer({ onDisconnect() { disconnected++; } });
  const { websocket } = createBunAdapter(server, options);
  const socket = { data: {}, send() { return 0; }, close() { closed++; } };
  websocket.open(socket);
  websocket.message(socket, frame(1));
  await Bun.sleep(1);
  expect(closed).toBe(1);
  websocket.close(socket);
  expect(disconnected).toBe(1);
  expect(server.stats().bufferedBytes).toBe(0);
});

const frame = id => encode({ kind: "request", route: "S.a", id, body: new Uint8Array() });

test("drain releases the next reply without repeating the accepted frame", async () => {
  const server = createServer();
  const { websocket } = createBunAdapter(server, options);
  const sent = [];
  const socket = { data: {}, send(bytes) { sent.push(bytes); return -1; }, close() {} };
  websocket.open(socket);
  websocket.message(socket, frame(1));
  websocket.message(socket, frame(2));
  await Bun.sleep(1);
  expect(sent.length).toBe(1);
  websocket.drain(socket);
  await Bun.sleep(1);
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
