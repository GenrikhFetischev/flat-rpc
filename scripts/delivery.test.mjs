import test from "node:test";
import assert from "node:assert/strict";
import { cargoOrder, remaining } from "./delivery.mjs";

test("rehearsal orders crates by dependency and refuses mixed versions", () => {
  const core = { name: "core", version: "1", dependencies: [] };
  const cli = { ...core, name: "cli", dependencies: [{ name: "core", path: "/core", req: "=1" }] };
  assert.deepEqual(cargoOrder([cli, core], "1"), ["core", "cli"]);
  assert.throws(() => cargoOrder([cli, { ...core, version: "2" }], "1"), /version/);
});

test("restarting skips matching archives and refuses conflicts before continuing", () => {
  const platform = { file: "platform", sha256: "alt", integrity: "abc" };
  const launcher = { file: "launcher", sha256: "def" };
  const plan = [platform, launcher];
  assert.deepEqual(remaining(plan, new Map([["platform", "abc"]])), [launcher]);
  assert.throws(() => remaining(plan, new Map([["launcher", "other"]])), /conflict/);
});
