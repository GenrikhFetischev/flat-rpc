import assert from "node:assert/strict";
import { execFileSync } from "node:child_process";
import { mkdirSync, mkdtempSync, readFileSync, readdirSync, writeFileSync } from "node:fs";
import { createConnection } from "flat-rpc";
import { encode, decode } from "flat-rpc/wire";
import { acceptOrReject, check } from "./harness.mjs";

const nightly = process.argv[2] === "fuzz";
assert(nightly || process.argv[2] === "pr");
const seed = Number(process.argv[3] ?? 93);
assert(Number.isSafeInteger(seed));
let state = seed;
function random(n) {
  state = (Math.imul(state, 1664525) + 1013904223) >>> 0;
  return Math.floor(state / 2 ** 32 * n);
}
mkdirSync("target/reliability", { recursive: true });
const dir = mkdtempSync("target/reliability/properties-");
const report = { seed, cases: {}, node: process.version };
function save() {
  report.maxRssKiB = process.resourceUsage().maxRSS;
  writeFileSync(dir + "/report.json", JSON.stringify(report, null, 2));
}
save();

const cli = "target/debug/flat-rpc";
const generated = mkdtempSync("target/schema-");
const args = ["--ts-role", "both", "--offline"];
execFileSync(cli, ["generate", "tests/integration/scalars/schema.fbs", "--ts", generated, ...args]);
writeFileSync(generated + "/package.json", '{"type":"module"}');
execFileSync("node_modules/.bin/tsc", ["--module", "nodenext", "--target", "es2022",
  "--strict", "--skipLibCheck", generated + "/rpc.ts"], { stdio: "inherit" });
const { EchoService } = await import("../../" + generated + "/rpc.js");
const draw = EchoService.methods.draw;

const properties = {
  frame(values) {
    const bytes = Uint8Array.from(values);
    const frame = acceptOrReject("frame", () => decode(bytes));
    if (frame) assert.deepEqual(encode(frame), bytes);
  },
  invalidUtf8(values) {
    assert.throws(() => draw.decode(Uint8Array.from(values)), {
      name: "TypeError", code: "ERR_ENCODING_INVALID_ENCODED_DATA",
    });
  },
  payload(values) {
    const drawing = acceptOrReject("payload", () => draw.decode(Uint8Array.from(values)));
    if (drawing) assert.deepEqual(draw.decode(draw.encode(drawing)), drawing);
  },
  nested(values) {
    let value = { sizes: values };
    for (const x of values) value = { tags: [String(x)], children: [value] };
    const body = draw.encode(value);
    const request = { id: (values[0] ?? 0) + 1, kind: "request", route: draw.route, body };
    const bytes = encode(request);
    assert.deepEqual(decode(bytes), request);
    assert.throws(() => decode(bytes, bytes.length - 1), RangeError);
    let result = draw.decode(body);
    for (const x of values.toReversed()) {
      assert.deepEqual(result.tags, [String(x)]);
      result = result.children[0];
    }
    assert.deepEqual(result.sizes, values);
  },
  async lifecycle(values) {
    const firstId = 0xffffffff - values.length;
    const ids = [];
    const caller = createConnection({
      bufferedAmount: 0, close() {}, send(bytes) { ids.push(decode(bytes).id); },
    }, { firstId, maxPending: 1 });
    const body = Uint8Array.of(42);
    for (const [i, action] of values.entries()) {
      const controller = new AbortController();
      const call = caller.call("Echo.Draw", body, {
        signal: controller.signal, timeoutMs: action === 1 || action >= 4 ? 1 : 10000,
      });
      const reply = encode({ id: firstId + i, kind: "success", body });
      assert.equal(ids[i], firstId + i);
      await assert.rejects(caller.call("Echo.Draw", body), { code: "Capacity" });
      if (action === 0) controller.abort();
      if (action === 2) caller.receive(reply);
      if (action === 3) caller.disconnected();
      // Microtasks beat the armed deadline. A same-delay timer registered
      // after the deadline loses, even when both timers become ready together.
      if (action === 4) queueMicrotask(() => controller.abort());
      if (action === 5) queueMicrotask(() => caller.receive(reply));
      const lateAbort = action === 6 && new Promise(resolve => setTimeout(() => {
        controller.abort();
        resolve();
      }, 1));
      if (action === 2 || action === 5) assert.deepEqual(await call, body);
      else await assert.rejects(call, { code: ["Aborted", "Timeout", "", "Disconnected", "Aborted", "", "Timeout"][action] });
      if (lateAbort) await lateAbort;
      caller.receive(reply);
      controller.abort();
      assert.equal(caller.pendingCount, 0);
      if (action === 3) break;
    }
    if (!values.includes(3)) {
      const last = caller.call("Echo.Draw", body);
      await assert.rejects(caller.call("Echo.Draw", body), { code: "IdExhausted" });
      caller.receive(encode({ id: 0xffffffff, kind: "success", body }));
      assert.deepEqual(await last, body);
    }
    await assert.rejects(caller.call("Echo.Draw", body), { code: "Disconnected" });
    assert.equal(caller.pendingCount, 0);
  },
  generation(values) {
    const types = ["int", "string", "[ubyte]", "[Item]", "bool"];
    const fields = values.map((n, i) => "f" + i + ":" + types[n] + ";");
    const path = generated + "/sample.fbs";
    writeFileSync(path, "table Item { id:int; " + fields.join(" ") + " } rpc_service Test { Echo(Item):Item; }");
    const generate = ["generate", path, "--ts", generated + "/sample", ...args];
    execFileSync(cli, generate);
    execFileSync(cli, [...generate, "--check"]);
  },
};

async function run(name, values) {
  await check(dir, name, values, properties[name]);
  report.cases[name] = (report.cases[name] ?? 0) + 1;
}
function mutate(bytes) {
  const values = [...bytes];
  if (random(3) === 0) values.length = random(values.length);
  else values[random(values.length)] ^= 1 << random(8);
  return values;
}
try {
  const corpus = "tests/reliability/regressions/";
  for (const file of readdirSync(corpus).sort()) {
    const { name, values } = JSON.parse(readFileSync(corpus + file));
    await run(name, values);
  }
  const error = readFileSync("protocol/fixtures/error.bin");
  for (let i = 0; i < (nightly ? 20000 : 64); i++) {
    const list = (n, max) => Array.from({ length: n }, () => random(max));
    const sizes = list(random(10) + 1, 256);
    await run("nested", sizes);
    const body = draw.encode({ children: [{ sizes }] });
    await run("payload", mutate(body));
    await run("frame", mutate(i % 2 ? error : encode({ kind: "request", id: i + 1, route: draw.route, body })));
    await run("lifecycle", list(6, 7));
    if (i % (nightly ? 100 : 32) === 0) await run("generation", list(random(10), 5));
  }
  report.passed = true;
} finally {
  save();
  console.log(report);
}
