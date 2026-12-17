import * as json from "./json.ts";
import * as raw from "./raw.ts";
import { createConnection, createEchoClient } from "./rpc.ts";

const now = () => performance.now();
function stats(times) {
  const sorted = times.toSorted((a, b) => a - b);
  const at = p => sorted[Math.ceil(sorted.length * p) - 1];
  return { p50: at(.5), p95: at(.95), p99: at(.99), max: sorted.at(-1) };
}

async function open(addr) {
  const ws = new WebSocket("ws://" + addr);
  ws.binaryType = "arraybuffer";
  await new Promise((resolve, reject) => {
    ws.onopen = resolve;
    ws.onerror = () => reject(Error("socket failed"));
  });
  const metrics = { peakBuffered: 0, bytes: 0 };
  const fifo = [];
  const transport = {
    get bufferedAmount() { return ws.bufferedAmount; },
    close() { ws.close(); },
    send(data) {
      ws.send(data);
      metrics.bytes += data.byteLength;
      metrics.peakBuffered = Math.max(metrics.peakBuffered, ws.bufferedAmount);
    },
  };
  const connection = createConnection(transport, { timeoutMs: 2000, maxPending: 32 });
  ws.onmessage = ({ data }) => {
    metrics.bytes += data.byteLength;
    const bytes = new Uint8Array(data);
    if (fifo.length) fifo.shift()(bytes);
    else connection.receive(bytes);
  };
  ws.onclose = connection.disconnected;
  const echo = data => new Promise(resolve => {
    fifo.push(resolve);
    transport.send(data);
  });
  return { connection, metrics, echo, fifo };
}

export async function load(addr) {
  const { connection, metrics } = await open(addr);
  const seed = 0xdecaf;
  let state = seed;
  const times = [];
  const failures = {};
  let peakPending = 0;
  const started = now();
  for (let batch = 0; batch < 500; batch++) {
    await Promise.all(Array.from({length: 20}, async (_, i) => {
      state = (Math.imul(state, 1664525) + 1013904223) >>> 0;
      const inject = state % 10 === 0;
      const bytes = raw.encode({label: String(batch * 20 + i), child: null, values: []});
      const start = now();
      const call = connection.call(inject ? "bench.Echo.Missing" : "bench.Echo.RoundTrip", bytes);
      peakPending = Math.max(peakPending, connection.pendingCount);
      try {
        const reply = await call;
        if (inject || reply.length !== bytes.length || reply.some((v, j) => bytes[j] !== v))
          throw Error("unexpected reply");
      } catch (e) {
        if (!inject || e.code !== "UnknownMethod") throw e;
        failures[e.code] = (failures[e.code] ?? 0) + 1;
      }
      times.push(now() - start);
    }));
  }
  const elapsed = now() - started;
  const pending = connection.pendingCount;
  connection.close();
  if (times.length !== 10000 || failures.UnknownMethod !== 1052 || pending || peakPending > 20 ||
      metrics.peakBuffered > (4 << 20) || Math.max(...times) > 2250) throw Error("load gate failed");
  return { seed, calls: times.length, failures, pending, peakPending, ...metrics,
    latencyMs: stats(times), callsPerSec: times.length * 1000 / elapsed, samplesUs: times.map(t => Math.round(t * 1000)) };
}

export async function run(addr, format, shape) {
  const { connection, metrics, echo, fifo } = await open(addr);
  const codec = format === "json" ? json : raw;
  const input = {
    label: "hello",
    child: shape === "nested" ? { label: "world" } : null,
    values: shape === "large" ? Array.from({length: 16384}, (_, i) => i) : [],
  };
  const times = [];
  let encodeMs = 0, decodeMs = 0;
  function worker() {
    let encoded, received;
    const send = async (route, bytes) => {
      encoded = now();
      const reply = await (route ? connection.call(route, bytes) : echo(bytes));
      received = now();
      return reply;
    };
    const client = createEchoClient(send);
    return async () => {
      const start = now();
      const result = format === "rpc"
        ? await client.roundTrip(input)
        : codec.decode(await send(null, codec.encode(input)));
      const end = now();
      if (result.label !== input.label || result.child?.label !== input.child?.label ||
          (result.values?.length ?? 0) !== input.values.length || result.values?.some((v, i) => v !== i))
        throw Error("echo mismatch");
      times.push(end - start);
      encodeMs += encoded - start;
      decodeMs += end - received;
    };
  }
  const workers = Array.from({length: 8}, worker);
  const batch = () => Promise.all(workers.map(one => one()));
  for (let i = 0; i < 4; i++) await batch();
  times.length = encodeMs = decodeMs = metrics.bytes = 0;
  const start = now();
  for (let i = 0; i < (shape === "large" ? 16 : 100); i++) await batch();
  const elapsed = now() - start;
  if (fifo.length || connection.pendingCount) throw Error("pending calls");
  connection.close();
  const n = times.length;
  return { format, shape, calls: n, latencyMs: stats(times), callsPerSec: n * 1000 / elapsed,
    encodeUs: encodeMs * 1000 / n, decodeUs: decodeMs * 1000 / n, bytes: metrics.bytes / n, samplesUs: times.map(t => Math.round(t * 1000)) };
}
