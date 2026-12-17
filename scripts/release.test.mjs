import { test } from "node:test";
import assert from "node:assert/strict";
import { releaseChannel } from "./release.mjs";

test("release tags and GitHub release type must agree with the package version", () => {
  assert.equal(releaseChannel("v0.1.0", false, "0.1.0"), "latest");
  assert.equal(releaseChannel("v0.1.0-beta.1", true, "0.1.0-beta.1"), "next");
  for (const [tag, prerelease, version] of [
    ["v0.1.1", false, "0.1.0"], ["0.1.0", false, "0.1.0"],
    ["v0.1.0", true, "0.1.0"], ["v0.1.0-alpha.1", false, "0.1.0-alpha.1"],
  ]) assert.throws(() => releaseChannel(tag, prerelease, version));
});
