import assert from "node:assert/strict";
import { execFileSync, spawn } from "node:child_process";
import { once } from "node:events";
import { mkdirSync, mkdtempSync, readFileSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { join, resolve } from "node:path";
import { createInterface } from "node:readline";
import { guide } from "./next-examples.mjs";

const hosts = guide("hosts");
const tutorial = guide("next");
const { version } = JSON.parse(readFileSync("packages/flat-rpc/package.json"));
const archive = resolve("target/delivery/flat-rpc-" + version + ".tgz");
const root = mkdtempSync(join(tmpdir(), "flat-rpc-hosts-"));
const runtime = join(root, "runtime");
const app = join(root, "echo-ts-ts");
const env = { ...process.env, PATH: resolve("target/debug") + ":" + process.env.PATH };
const shell = (command, cwd = app) => execFileSync("sh", ["-ec", command], {
  cwd, env, encoding: "utf8", timeout: 180000, stdio: ["ignore", "pipe", "inherit"],
});

try {
  const pkg = join(runtime, "packages/flat-rpc");
  mkdirSync(pkg, { recursive: true });
  execFileSync("tar", ["-xzf", archive, "-C", pkg, "--strip-components=1"]);
  shell(tutorial("TypeScript to TypeScript"), runtime);
  const caller = join(app, "caller.ts");
  const original = readFileSync(caller, "utf8");
  writeFileSync(caller, original.replaceAll('"hello"', '"hi"'));
  assert.equal(shell("flat-rpc verify").trim(), "hi");
  writeFileSync(caller, original);
  assert.equal(shell("flat-rpc verify").trim(), "hello");
  for (const file of ["service.mjs", "node.mjs", "bun.mjs", "deno.mjs", "worker.mjs", "local.mjs"]) {
    writeFileSync(join(app, file), hosts(file));
  }
  for (const label of ["Node.js", "Bun", "Deno", "Workers"]) {
    if (label === "Workers") shell(hosts("Install local Workers tools"));
    const child = spawn("sh", ["-ec", "exec " + hosts(label)], {
      cwd: app, env, stdio: ["ignore", "pipe", "inherit"],
    });
    const exited = once(child, "exit");
    try {
      const lines = createInterface({ input: child.stdout });
      const [address] = await Promise.race([
        once(lines, "line", { signal: AbortSignal.timeout(15000) }),
        exited.then(() => { throw Error(label + " exited before listening"); }),
      ]);
      assert.match(address, /^ws:\/\/127\.0\.0\.1:\d+$/);
      assert.equal(shell(hosts("Send a call").replace("PORT", new URL(address).port)).trim(), "hello");
      console.log(label, "returned hello");
    } finally {
      child.kill();
      const force = setTimeout(() => child.kill("SIGKILL"), 5000);
      await exited;
      clearTimeout(force);
    }
  }
} finally {
  rmSync(root, { recursive: true, force: true });
}
