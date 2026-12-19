import os from "node:os";
import { readdirSync, statSync } from "node:fs";
import { encode as frame } from "flat-rpc/wire";
import { build } from "esbuild";
import { chromium } from "playwright";
import { WebSocketServer } from "ws";
import { createNodeServer } from "flat-rpc/node";
import { createServer } from "flat-rpc/server";
import { once } from "node:events";
import { execFileSync } from "node:child_process";

execFileSync("target/debug/flat-rpc", [
  "generate",
  "benchmarks/schema.fbs",
  "--ts",
  "benchmarks/generated",
  "--ts-role",
  "both",
]);
execFileSync("node_modules/.bin/tsc", [
  "--noEmit", "--strict", "--allowJs", "--checkJs", "--target", "es2022",
  "--module", "nodenext", "benchmarks/JSON.mjs",
], { stdio: "inherit" });
process.chdir("benchmarks");
const rows = [];
const smoke = process.argv.includes("--smoke");
const browser = await chromium.launch({ timeout: 30000 });
const environment = {
  node: process.version,
  chromium: browser.version(),
  os: os.platform(),
  release: os.release(),
  arch: os.arch(),
  cpu: os.cpus()[0].model,
  logicalCPUs: os.cpus().length,
  memoryBytes: os.totalmem(),
};
const count = smoke ? 5 : 1000,
  warmup = smoke ? 1 : 100;
function average(fn) {
  let last;
  for (let i = 0; i < warmup; i++) last = fn();
  const start = process.hrtime.bigint();
  for (let i = 0; i < count; i++) last = fn();
  const elapsed = process.hrtime.bigint() - start;
  if (!last) throw Error("missing codec output");
  return Number(elapsed) / 1000 / count;
}
try {
  for (const format of [
    "flat-rpc",
    "JSON",
    "FlatBuffers",
    "MessagePack",
    "Protobuf",
  ]) {
    const rpc = format === "flat-rpc";
    const source = rpc ? "./generated/rpc-server.ts" : "./" + format + ".mjs";
    await build({
      entryPoints: [process.cwd() + "/" + source],
      platform: "node",
      bundle: true,
      packages: "external",
      format: "esm",
      outfile: process.cwd() + "/generated/" + format + ".mjs",
    });
    const mod = await import("./generated/" + format + ".mjs");
    const codec = rpc ? mod.EchoService.methods.roundTrip : mod;
    const host = rpc
      ? createNodeServer(
          createServer().register(mod.EchoService, { roundTrip: (x) => x }),
          { origins: ["null"], allowMissingOrigin: false },
        )
      : new WebSocketServer({ host: "127.0.0.1", port: 0 });
    if (rpc) host.listen(0, "127.0.0.1");
    else
      host.on("connection", (socket) => {
        socket.binaryType = "arraybuffer";
        socket.on("message", (data) =>
          socket.send(codec.encode(codec.decode(new Uint8Array(data)))),
        );
      });
    await once(host, "listening");
    try {
      const entry = rpc
        ? 'export {connect} from "./flat-rpc.mjs"'
        : 'import * as codec from "' +
          source +
          '"; import {connect as raw} from "./raw.mjs"; export const connect=url=>raw(url,codec)';
      const bundle = await build({
        stdin: { contents: entry, resolveDir: process.cwd() },
        bundle: true,
        minify: true,
        globalName: "api",
        write: false,
      });
      for (const [shape, value] of Object.entries({
        small: { id: 42, values: [] },
        nested: { id: 42, child: { name: "Hello 世界" }, values: [1, 2, 3] },
        vector: { id: 42, values: Array.from({ length: 16384 }, (_, i) => i) },
      })) {
        const timer = setTimeout(() => {
          console.error("case timeout");
          process.exit(1);
        }, 60000);
        const page = await browser.newPage();
        console.error(format, shape);
        page.on("pageerror", console.error);
        await page.addScriptTag({ content: bundle.outputFiles[0].text });
        const result = await page.evaluate(
          async ({ url, value, count, warmup }) => {
            const { echo, close } = await api.connect(url);
            const latencyUs = [];
            const check = (reply) => {
              if (
                reply.id !== value.id ||
                reply.child?.name !== value.child?.name ||
                JSON.stringify(reply.values) !== JSON.stringify(value.values)
              )
                throw Error("echo mismatch");
            };
            for (let i = 0; i < warmup; i++) check(await echo(value));
            const begin = performance.now();
            let reply;
            for (let i = 0; i < count; i++) {
              const start = performance.now();
              reply = await echo(value);
              latencyUs.push(Math.round((performance.now() - start) * 1000));
            }
            const elapsed = performance.now() - begin;
            check(reply);
            close();
            return { latencyUs, callsPerSecond: (count * 1000) / elapsed };
          },
          {
            url: "ws://127.0.0.1:" + host.address().port,
            value,
            count,
            warmup,
          },
        );
        const rssBytes = process.memoryUsage().rss;
        const body = codec.encode(value);
        const payloadBytes = body.length;
        const requestBytes = rpc
          ? frame({ kind: "request", id: 1, body, route: "Echo.RoundTrip" })
              .length
          : payloadBytes;
        const replyBytes = rpc
          ? frame({ kind: "success", id: 1, body }).length
          : payloadBytes;
        const sorted = result.latencyUs.toSorted((a, b) => a - b);
        const percentile = (p) => sorted[Math.ceil((p * count) / 100) - 1];
        const generatedBytes = readdirSync("generated")
          .filter(
            (name) =>
              name.endsWith(".ts") &&
              (rpc || (format === "FlatBuffers" && !name.startsWith("rpc"))),
          )
          .reduce((sum, name) => sum + statSync("generated/" + name).size, 0);
        rows.push({
          format,
          shape,
          p50: percentile(50),
          p95: percentile(95),
          p99: percentile(99),
          rssBytes,
          payloadBytes,
          requestBytes,
          replyBytes,
          generatedBytes,
          bundleBytes: bundle.outputFiles[0].contents.length,
          encodeUs: average(() => codec.encode(value)),
          decodeUs: average(() => codec.decode(body)),
          ...result,
        });
        await page.close();
        clearTimeout(timer);
      }
    } finally {
      host.close();
    }
  }
} finally {
  await browser.close();
}
console.log(JSON.stringify({ environment, count, warmup, rows }));
