import assert from "node:assert/strict";
import { execFileSync } from "node:child_process";

const { rows } = JSON.parse(
  execFileSync(process.execPath, ["benchmarks/run.mjs", "--smoke"], {
    timeout: 60000,
  }),
);
assert.equal(rows.length, 15);
for (const format of [
  "flat-rpc",
  "JSON",
  "FlatBuffers",
  "MessagePack",
  "Protobuf",
]) {
  for (const shape of ["small", "nested", "vector"]) {
    const row = rows.find((r) => r.format === format && r.shape === shape);
    assert.equal(row.latencyUs.length, 5);
    for (const key of [
      "callsPerSecond",
      "rssBytes",
      "requestBytes",
      "replyBytes",
      "payloadBytes",
      "bundleBytes",
      "encodeUs",
      "decodeUs",
    ])
      assert.ok(row[key] > 0, key);
    assert.equal(
      row.generatedBytes > 0,
      ["flat-rpc", "FlatBuffers"].includes(format),
    );
    assert.ok(
      row.p50 <= row.p95 &&
        row.p95 <= row.p99 &&
        row.p99 === Math.max(...row.latencyUs),
    );
  }
}
