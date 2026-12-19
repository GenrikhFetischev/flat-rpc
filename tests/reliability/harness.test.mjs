import test from "node:test";
import assert from "node:assert/strict";
import { mkdtempSync, readFileSync, rmSync } from "node:fs";
import { tmpdir } from "node:os";
import { check } from "./harness.mjs";

test("failure artifact replays the smallest remaining trigger", async t => {
  const dir = mkdtempSync(tmpdir() + "/property-");
  t.after(() => rmSync(dir, { recursive: true }));
  const property = async values => assert(!values.includes(9), "nine");
  await assert.rejects(check(dir, "example", [1,9,3,9], property), /nine/);
  const failure = JSON.parse(readFileSync(dir + "/failure.json"));
  assert.deepEqual(failure, { name: "example", values: [9] });
  await assert.rejects(property(failure.values), /nine/);
});

test("unexpected decoder RangeErrors remain failures", async () => {
  const { acceptOrReject } = await import("./harness.mjs");
  for (const kind of ["payload", "frame"]) {
    assert.throws(() => acceptOrReject(kind, () => {
      throw new RangeError("Offset is outside the bounds of the DataView");
    }), /outside the bounds/);
  }
});
