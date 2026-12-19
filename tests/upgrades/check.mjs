import { spawn, execFileSync } from "node:child_process";
import assert from "node:assert/strict";
import { once } from "node:events";
import { createInterface } from "node:readline";

const node = process.execPath;
const betaJs = [node, "beta/out/caller.js"];
const betaRust = ["beta/target/debug/responder"];
for (const [caller, responder] of [
  [betaJs, [node, "current/out/responder.js"]],
  [["current/target/debug/caller"], betaRust],
  [betaJs, ["current/target/debug/responder"]],
  [[node, "current/out/caller.js"], betaRust],
]) {
  const child = spawn(responder[0], responder.slice(1), { stdio: ["ignore", "pipe", "inherit"], timeout: 30000 });
  try {
    const [url] = await Promise.race([
      once(createInterface({ input: child.stdout }), "line"),
      once(child, "exit").then(() => { throw Error("Responder exited before listening"); }),
    ]);
    const result = execFileSync(caller[0], [...caller.slice(1), url], { encoding: "utf8", timeout: 15000 });
    assert.equal(result.trim(), "hello");
    console.log(caller.at(-1), "→", responder.at(-1), "passed");
  } finally {
    child.kill();
  }
}
