// Run from the temporary consumer created by scripts/rehearse.sh.
import assert from "node:assert/strict";
import { execFileSync } from "node:child_process";
import { existsSync } from "node:fs";
import { guide } from "./next-examples.mjs";

const tutorial = guide("next");
const languages = { Rust: "rs", TypeScript: "ts" };
for (const [caller, clientExt] of Object.entries(languages)) {
  for (const [responder, serverExt] of Object.entries(languages)) {
    const label = caller + " to " + responder;
    const command = tutorial(label);
    const output = execFileSync("sh", ["-ec", command], {
      encoding: "utf8",
      stdio: ["ignore", "pipe", "inherit"],
      timeout: 180000,
    });
    assert.equal(output.trim().split("\n").at(-1), "hello", label);
    const app = `../echo-${clientExt}-${serverExt}`;
    for (const [role, ext] of [["caller", clientExt], ["responder", serverExt]]) {
      const entry = ext === "rs" ? `src/bin/${role}.rs` : `${role}.ts`;
      assert(existsSync(`${app}/${entry}`), label + " requires " + entry);
    }
    console.log(label, "passed");
  }
}
