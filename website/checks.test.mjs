import { test } from "node:test";
import assert from "node:assert/strict";
import { snippets, checkLinks } from "./checks.mjs";

test("snippets must have one matching label", () => {
  const block = { label: "Terminal", code: "node client.mjs" };
  assert.throws(() => snippets([])("Terminal"), /Terminal/);
  assert.throws(() => snippets([block, block])("Terminal"), /Terminal/);
  assert.equal(snippets([block])("Terminal"), block.code);
});

test("reject unknown packages and missing repository paths", () => {
  assert.throws(() => checkLinks(["https://www.npmjs.com/package/flat-rp"]));
  assert.throws(() =>
    checkLinks([
      "https://github.com/GenrikhFetischev/flat-rpc/blob/main/missing.md",
    ]),
  );
});
