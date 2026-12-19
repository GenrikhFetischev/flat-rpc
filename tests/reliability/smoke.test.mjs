import test from "node:test";
import assert from "node:assert/strict";
import { execFileSync } from "node:child_process";

test("calibration exercises every workload and releases resources", () => {
  const output = execFileSync(process.execPath, ["tests/reliability/endurance.mjs", "smoke"], {
    encoding: "utf8", timeout: 30000,
  });
  const result = JSON.parse(output);
  for (const name of ["sequential", "capacity", "connections", "reconnects", "cancellations", "sustained"]) {
    assert(result.scenarios[name].count > 0, name);
  }
  assert.equal(result.peak.connections, result.plan.connections);
  assert.equal(result.peak.activeCalls, result.plan.capacity);
  assert(result.peak.maxRssKiB > 0);
  assert.deepEqual(result.cleanup, { connections: 0, activeCalls: 0, bufferedBytes: 0, pending: 0, sockets: 0 });
});
