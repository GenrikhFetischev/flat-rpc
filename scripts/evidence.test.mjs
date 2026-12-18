import { test } from "node:test";
import assert from "node:assert/strict";
import { inventory, scan } from "./evidence.mjs";

test("release inventory includes locked targets, scoped npm packages and the native compiler", () => {
  const cargo = [{ name: "bytes", version: "1.2.3", source: "registry", license: "MIT" }];
  const npm = { "node_modules/@types/ws": { version: "8.0.0", license: "MIT" },
    "node_modules/flat-rpc": { link: true } };
  const { components, bomFormat } = inventory(cargo, npm);
  assert.equal(bomFormat, "CycloneDX");
  assert.deepEqual(components.map(c => c.purl).sort(), [
    "pkg:cargo/bytes@1.2.3", "pkg:github/google/flatbuffers@v26.12.11", "pkg:npm/%40types/ws@8.0.0",
  ]);
  assert.ok(components.every(c => c.licenses.length));
});

test("OSV maps findings to components and fails closed on incomplete scans", async () => {
  const components = [{ purl: "pkg:cargo/x@1" }, { purl: "pkg:npm/y@2" }];
  const reply = results => async () => Response.json({ results });
  await assert.rejects(scan(components, reply([[], {}])), /Incomplete/);
  await assert.rejects(scan(components, reply([{ vulns: null }, {}])), /Incomplete/);
  const findings = await scan(components, reply([{}, { vulns: [{ id: "TEST" }] }]));
  assert.deepEqual(findings, [{ purl: "pkg:npm/y@2", id: "TEST" }]);
  await assert.rejects(scan(components, reply([{}])), /Incomplete/);
  await assert.rejects(scan(components, reply([{}, { next_page_token: "more" }])), /Incomplete/);
  await assert.rejects(scan(components, async () => new Response(null, { status: 503 })), /503/);
});
