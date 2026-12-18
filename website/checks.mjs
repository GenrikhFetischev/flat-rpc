import assert from "node:assert/strict";
import { execFileSync } from "node:child_process";

export function snippets(blocks) {
  return (label) => {
    const matches = blocks.filter((block) => block.label === label);
    assert.equal(
      matches.length,
      1,
      "Expected exactly one snippet named " + label,
    );
    return matches[0].code;
  };
}

const repo = "https://github.com/GenrikhFetischev/flat-rpc";
const beta = "v0.1.0-beta.1";
const git = (...args) =>
  execFileSync("git", args, {
    encoding: "utf8",
    stdio: ["ignore", "pipe", "pipe"],
  }).trim();

export function checkLinks(links) {
  for (const href of links) {
    if (
      [
        repo,
        "https://crates.io/crates/flat-rpc",
        "https://www.npmjs.com/package/flat-rpc",
      ].includes(href)
    )
      continue;
    if (href === repo + "#observe-calls") {
      assert.match(git("show", "origin/main:README.md"), /^## Observe calls$/m);
      continue;
    }
    if (href === repo + "/releases/tag/" + beta) {
      git("rev-parse", "--verify", "refs/tags/" + beta + "^{commit}");
      continue;
    }
    assert(href.startsWith(repo + "/"), href);
    const match = /^\/(blob|tree)\/([^/]+)\/(.+)$/.exec(
      href.slice(repo.length),
    );
    assert(match, href);
    const [, type, ref, path] = match;
    assert([beta, "main"].includes(ref), href);
    const rev = ref === beta ? "refs/tags/" + beta : "origin/main";
    assert.equal(git("cat-file", "-t", rev + ":" + path), type, href);
  }
}
