import assert from "node:assert/strict";
import { execFileSync } from "node:child_process";
import { mkdtempSync, rmSync } from "node:fs";
import { tmpdir } from "node:os";
import { join, resolve } from "node:path";

const root = mkdtempSync(join(tmpdir(), "echo demo "));
const languages = ["rust", "typescript"];
const cli = resolve("target/debug/flat-rpc");

function verify(caller, responder, transport) {
  const cwd = join(root, [caller, responder, transport].join("-"));
  console.log(cwd);
  execFileSync(cli, [
    "init", cwd, "--local-runtime", resolve("."),
    "--caller", caller, "--responder", responder, "--transport", transport,
  ]);
  const result = execFileSync("python3", ["verify.py"], {
    cwd, timeout: 120000, encoding: "utf8",
    env: {
      ...process.env,
      PATH: resolve("target/debug") + ":" + process.env.PATH,
      npm_config_audit: "false",
    },
  });
  assert.match(result, /^hello$/m);
}

try {
  execFileSync("npm", ["run", "build", "--workspace", "flat-rpc"]);
  for (const caller of languages) {
    verify(caller, caller, "in-memory");
    for (const responder of languages) verify(caller, responder, "websocket");
  }
} finally {
  rmSync(root, { recursive: true, force: true });
}
