import assert from "node:assert/strict";
import { execFileSync } from "node:child_process";
import { build } from "esbuild";
import { chromium } from "playwright";
import { Miniflare, convertV4MiniflareOptions } from "miniflare";
import { readFileSync, copyFileSync, mkdtempSync, rmSync, writeFileSync, readdirSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";

const root = mkdtempSync(join(tmpdir(), "flat-rpc-packed-"));
try {
  execFileSync("npm", ["pack", "--silent", "--pack-destination", root]);
  const archive = join(root, readdirSync(root).find(file => file.endsWith(".tgz")));
  const versions = JSON.parse(readFileSync("package.json", "utf8")).peerDependencies.flatbuffers.split(/\s*\|\|\s*/);
  for (const version of versions) {
    assert.match(version, /^\d+\.\d+\.\d+$/, "Test each declared peer as an exact version");
    console.log("Testing packed runtime with flatbuffers", version);
    const cwd = mkdtempSync(join(root, "consumer-"));
    const run = (command, ...args) => execFileSync(command, args, { cwd, stdio: "inherit" });
    writeFileSync(join(cwd, "package.json"), '{"private":true,"type":"module"}');
    run("npm", "install", "--strict-peer-deps", "--ignore-scripts", "--no-audit", "--no-fund",
      archive, "flatbuffers@" + version);
    assert(!readdirSync(join(cwd, "node_modules")).includes("ws"));
    copyFileSync("test/workers/consumer.mjs", join(cwd, "consumer.mjs"));
    function entry(host, name) {
      return `import { check } from "./consumer.mjs";
        import { ${name} as adapter } from "flat-rpc/${host}";
        await check(adapter);`;
    }
    writeFileSync(join(cwd, "bun.mjs"), entry("bun", "createBunAdapter"));
    run("bun", "--no-install", "bun.mjs");
    writeFileSync(join(cwd, "deno.mjs"), entry("deno", "createUpgradeHandler"));
    run("deno", "run", "--cached-only", "--node-modules-dir=manual", "deno.mjs");

    const bundle = async (contents, format) => (await build({
      stdin: { contents, resolveDir: cwd }, bundle: true, platform: "browser", format, write: false,
    })).outputFiles[0].text;
    const script = await bundle(`
      import { check } from "./consumer.mjs";
      import { createUpgradeHandler } from "flat-rpc/workers";
      export default { async fetch() {
        await check(createUpgradeHandler);
        return new Response("ok");
      } };
    `, "esm");
    const runtime = new Miniflare(convertV4MiniflareOptions({
      modules: true, script, compatibilityDate: "2026-07-30",
    }));
    try {
      assert.equal(await (await runtime.dispatchFetch("http://localhost")).text(), "ok");
    } finally {
      await runtime.dispose();
    }

    const browser = await chromium.launch();
    try {
      const page = await browser.newPage();
      await page.evaluate(() => {
        delete globalThis.WebSocket;
        if ("WebSocket" in globalThis) throw Error("WebSocket still present");
      });
      await page.evaluate(await bundle(`
        import { check } from "./consumer.mjs";
        globalThis.check = check;
      `, "iife"));
      await page.evaluate(() => globalThis.check());
    } finally {
      await browser.close();
    }

    run("npm", "install", "--ignore-scripts", "--no-audit", "--no-fund", "ws@8.23.3");
    writeFileSync(join(cwd, "node.mjs"), entry("node", "createNodeServer"));
    run(process.execPath, "node.mjs");
  }
} finally {
  rmSync(root, { recursive: true, force: true });
}
