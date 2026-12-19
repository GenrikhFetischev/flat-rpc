import assert from "node:assert/strict";
import { once } from "node:events";
import { mkdirSync, writeFileSync } from "node:fs";
import { cpus, arch, platform, totalmem } from "node:os";
import { setTimeout as sleep } from "node:timers/promises";
import { createServer } from "flat-rpc/server";
import { createNodeServer } from "flat-rpc/node";
import { connectInMemory } from "flat-rpc/testing";
import { connectWebSocket } from "flat-rpc/websocket";

const mode = process.argv[2];
assert(["smoke", "nightly"].includes(mode));
const plan = mode === "smoke"
  ? { sequential: 256, capacity: 4, connections: 8, reconnects: 2, cancellations: 128, sustainedMs: 300 }
  : { sequential: 100000, capacity: 64, connections: 1000, reconnects: 1000, cancellations: 100000, sustainedMs: 1800000 };
const peak = {};
const scenarios = {};
const report = { mode, plan, peak, scenarios,
  host: { node: process.version, arch: arch(), os: platform(), cpu: cpus()[0]?.model, totalmem: totalmem() } };
mkdirSync("target/reliability", { recursive: true });
function save() {
  writeFileSync("target/reliability/" + mode + ".json", JSON.stringify(report, null, 2));
}

const echo = { route: "Echo.Copy", decode: x => x, encode: x => x };
const rpc = createServer({ maxHandlers: plan.capacity, maxActiveCalls: plan.capacity })
  .register({ name: "Echo", methods: { copy: echo } }, { copy: x => x });
const local = connectInMemory(rpc);
await local.ready;
const sockets = new Set();
const host = createNodeServer(rpc, { origins: [], allowMissingOrigin: true });
host.on("connection", socket => {
  sockets.add(socket);
  socket.once("close", () => sockets.delete(socket));
});
host.listen(0, "127.0.0.1");
await once(host, "listening");
const url = "ws://127.0.0.1:" + host.address().port;

function resources() {
  const { connections, activeCalls, bufferedBytes } = rpc.stats();
  return { connections, activeCalls, bufferedBytes, pending: local.pendingCount, sockets: sockets.size };
}
function sample() {
  const { heapUsed, external } = process.memoryUsage();
  const maxRssKiB = process.resourceUsage().maxRSS;
  for (const [key, value] of Object.entries({ ...resources(), heapUsed, external, maxRssKiB })) {
    peak[key] = Math.max(peak[key] ?? 0, value);
  }
  assert(peak.maxRssKiB < 512 * 1024, "512 MiB RSS limit exceeded");
  assert(peak.activeCalls <= plan.capacity && peak.pending <= plan.capacity);
}
async function scenario(name, run) {
  const start = performance.now();
  report.current = name;
  save();
  const count = await run();
  scenarios[name] = { count, ms: performance.now() - start };
  sample();
  delete report.current;
  save();
}
async function until(done) {
  const start = performance.now();
  while (!done()) {
    assert(performance.now() - start < 5000, "connection transition timed out");
    await sleep(5);
  }
}
async function roundTrip(connection, index) {
  const body = Uint8Array.of(index, index >> 8, index >> 16);
  assert.deepEqual(await connection.call(echo.route, body), body);
}

try {
  await scenario("sequential", async () => {
    for (let i = 0; i < plan.sequential; i++) {
      await roundTrip(local, i);
      if (!(i % 256)) sample();
    }
    return plan.sequential;
  });
  await scenario("capacity", async () => {
    const batches = Math.ceil(plan.sequential / plan.capacity);
    for (let i = 0; i < batches; i++) {
      const calls = Array.from({ length: plan.capacity }, (_, j) => roundTrip(local, j));
      sample();
      assert.equal(rpc.stats().activeCalls, plan.capacity);
      await Promise.all(calls);
    }
    return batches * plan.capacity;
  });
  await scenario("cancellations", async () => {
    for (let i = 0; i < plan.cancellations; i++) {
      const controller = new AbortController();
      const call = local.call(echo.route, Uint8Array.of(i), { signal: controller.signal });
      controller.abort();
      await assert.rejects(call, { code: "Aborted" });
      assert.equal(local.pendingCount, 0);
      if (!(i % 256)) sample();
    }
    await roundTrip(local, 42);
    return plan.cancellations;
  });
  // Pace sustained traffic at half measured sequential throughput, capped at 2k/s.
  const rate = Math.max(1, Math.min(2000, Math.floor(500 * plan.sequential / scenarios.sequential.ms)));
  report.targetCallsPerSecond = rate;
  await scenario("sustained", async () => {
    const start = performance.now();
    let count = 0;
    while (performance.now() - start < plan.sustainedMs) {
      for (let i = 0; i < Math.ceil(rate / 50); i++) await roundTrip(local, count++);
      sample();
      if (count % 10000 === 0) save();
      await sleep(Math.min(1000, start + count * 1000 / rate - performance.now()));
    }
    return count;
  });
  local.close();
  await until(() => !rpc.stats().connections);

  await scenario("connections", async () => {
    const clients = [];
    try {
      while (clients.length < plan.connections) {
        const batch = Math.min(plan.capacity, plan.connections - clients.length);
        await Promise.all(Array.from({ length: batch }, async () => {
          const client = await connectWebSocket(url);
          clients.push(client);
          await roundTrip(client, clients.length);
        }));
        sample();
      }
      assert.equal(rpc.stats().connections, plan.connections);
    } finally {
      for (const client of clients) client.close();
    }
    await until(() => !sockets.size && !rpc.stats().connections);
    return clients.length;
  });
  await scenario("reconnects", async () => {
    let opens = 0;
    const client = await connectWebSocket(url, {
      reconnect: { maxAttempts: 1 },
      onStateChange(state) { if (state === "open") opens++; },
    });
    try {
      await roundTrip(client, 0);
      for (let i = 1; i <= plan.reconnects; i++) {
        assert.equal(sockets.size, 1);
        for (const socket of sockets) socket.destroy();
        await until(() => opens === i + 1);
        await roundTrip(client, i);
        sample();
      }
    } finally {
      client.close();
    }
    await until(() => !sockets.size && !rpc.stats().connections);
    return opens - 1;
  });
} finally {
  local.close();
  for (const socket of sockets) socket.destroy();
  await rpc.shutdown();
  await new Promise(resolve => host.close(resolve));
  report.cleanup = resources();
  report.stats = rpc.stats();
  save();
  console.log(JSON.stringify(report));
}
assert.deepEqual(report.cleanup, { connections: 0, activeCalls: 0, bufferedBytes: 0, pending: 0, sockets: 0 });
assert.equal(report.stats.completed, Object.values(scenarios).reduce((sum, s) => sum + s.count, 2));
