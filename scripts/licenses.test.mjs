import { test } from "node:test";
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { execFileSync } from "node:child_process";
import { dirname, join } from "node:path";

const { packages } = JSON.parse(execFileSync("cargo", ["metadata", "--locked", "--format-version", "1", "--no-deps"]));
const npm = "packages/flat-rpc";
const runtime = JSON.parse(readFileSync(join(npm, "package.json")));
for (const pkg of [...packages, runtime]) {
  const dir = pkg.manifest_path ? dirname(pkg.manifest_path) : npm;
  test(dir + " carries both first-party licenses", () => {
    assert.equal(pkg.license, "MIT OR Apache-2.0");
    for (const file of ["LICENSE-MIT", "LICENSE-APACHE"]) {
      assert.equal(readFileSync(join(dir, file), "utf8"), readFileSync(file, "utf8"));
    }
  });
}

test("first-party runtime, CLI and build packages move together", () => {
  for (const pkg of packages) {
    assert.equal(pkg.version, runtime.version, pkg.name);
    for (const dep of pkg.dependencies.filter(dep => dep.path)) {
      assert.equal(dep.req, "=" + runtime.version, dep.name);
    }
  }
});
