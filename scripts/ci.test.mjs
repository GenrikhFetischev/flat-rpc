import { execFileSync } from "node:child_process";
import { test } from "node:test";
import assert from "node:assert/strict";
import { notesChecks } from "./ci.mjs";

test("Notes runs conformance on PRs, Chromium on main and load nightly, with both on release", () => {
  const core = ["examples/notes/check.sh"];
  const browser = [...core, "--browser"];
  const perf = ["examples/notes/perf/check.sh"];
  assert.deepEqual(notesChecks("pull_request"), [core]);
  assert.deepEqual(notesChecks("push", "refs/heads/main"), [browser]);
  assert.deepEqual(notesChecks("schedule"), [browser, perf]);
  assert.deepEqual(notesChecks("release"), [browser, perf]);
  assert.throws(() => notesChecks("push", "refs/heads/topic"));
  assert.throws(() => notesChecks("unknown"));
});

test("the required check rejects missing, unsuccessful or skipped jobs", () => {
  const run = jobs => execFileSync(process.execPath, ["scripts/ci.mjs", "gate"], {
    env: { ...process.env, JOBS: JSON.stringify(jobs) }, stdio: "pipe",
  });
  const success = { result: "success" };
  const jobs = { notes: success, typescript: success, packages: success, native: success, delivery: success, interop: success, compilers: success };
  for (const job of Object.keys(jobs)) {
    for (const result of ["failure", "cancelled", "skipped", undefined]) {
      assert.throws(() => run({ ...jobs, [job]: result && { result } }), { status: 1 });
    }
  }
  run(jobs);
  assert.throws(() => run({ ...jobs, browser: { result: "failure" } }), { status: 1 });
  run({ ...jobs, browser: success });
});
