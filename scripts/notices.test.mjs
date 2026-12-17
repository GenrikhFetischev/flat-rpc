import { test } from "node:test";
import assert from "node:assert/strict";
import { inventory } from "./notices.mjs";

test("inventory keeps multiple versions and upstream notices, and flags missing texts", () => {
  const pkg = (version, source = "registry") => ({
    name: "test", version, source, license: "MIT", manifest_path: version + "/Cargo.toml",
  });
  const result = inventory([pkg("1"), pkg("2"), pkg("3", null)], dir =>
    dir === "1" ? ["LICENSE", "NOTICES.md", "README.md"] : ["NOTICE", "AUTHORS"]);
  assert.deepEqual(result.map(p => p.version), ["1", "2"]);
  assert.deepEqual(result[0].files, ["LICENSE", "NOTICES.md"]);
  assert.equal(result[0].missing, false);
  assert.deepEqual(result[1].files, ["AUTHORS", "NOTICE"]);
  assert.equal(result[1].missing, true);
});
