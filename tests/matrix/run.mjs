import assert from "node:assert/strict";
import { execFile, execFileSync, spawn } from "node:child_process";
import { once } from "node:events";
import { copyFileSync, mkdirSync, mkdtempSync, readFileSync, rmSync, writeFileSync } from "node:fs";
import { createServer } from "node:http";
import { createRequire } from "node:module";
import { tmpdir } from "node:os";
import { join, resolve } from "node:path";
import { createInterface } from "node:readline";
import { pathToFileURL } from "node:url";
import { promisify } from "node:util";

const tools = createRequire(resolve("packages/flat-rpc/test/workers/package.json"));
const { build } = tools("esbuild");
const { chromium, firefox, webkit } = tools("playwright");
const { Miniflare, convertV4MiniflareOptions } = tools("miniflare");
const cwd = mkdtempSync(join(tmpdir(), "flat-rpc-matrix-"));
const delivery = resolve("target/delivery");
const { version } = JSON.parse(readFileSync("packages/flat-rpc/package.json"));
const run = (cmd, ...args) => execFileSync(cmd, args, { cwd, stdio: "inherit" });

function prepare() {
  // Build and run outside the checkout, including the generated consumer.
  writeFileSync(join(cwd, "package.json"), '{"private":true,"type":"module"}');
  run("npm", "install", "--ignore-scripts", "--no-audit", "--no-fund",
    join(delivery, "flat-rpc-" + version + ".tgz"), "flatbuffers@25.9.23", "ws@8.23.3");
  for (const file of ["check.mjs", "service.mjs", "host.mjs"]) {
    copyFileSync("tests/matrix/" + file, join(cwd, file));
  }
  copyFileSync("examples/notes/workspace/desk.fbs", join(cwd, "desk.fbs"));
  run(resolve("target/debug/flat-rpc"), "generate", "desk.fbs",
    "--rust", "generated/desk", "--rust-role", "both", "--js", "generated/desk", "--js-role", "both");
  mkdirSync(join(cwd, "src"));
  copyFileSync("examples/notes/examples/notes.rs", join(cwd, "src/main.rs"));
  const patches = ["flat-rpc", "flat-rpc-core", "flat-rpc-server", "flat-rpc-client", "flat-rpc-websocket"].map(name => {
    const dir = name + "-" + version;
    run("tar", "-xzf", join(delivery, dir + ".crate"));
    return name + ' = { path = "' + dir + '" }';
  });
  writeFileSync(join(cwd, "Cargo.toml"), `[package]
name = "matrix"
version = "0.0.0"
edition = "2021"
[dependencies]
flat-rpc-server = "=${version}"
flat-rpc-websocket = { version = "=${version}", features = ["client"] }
flat-rpc = { version = "=${version}", features = ["client"] }
flatbuffers = "=26.12.11"
tokio = { version = "1", features = ["net", "rt", "macros"] }
[patch.crates-io]
${patches.join("\n")}
`);
  const metadata = JSON.parse(execFileSync("cargo", ["metadata", "--format-version", "1"],
    { cwd, maxBuffer: 16 << 20 }));
  for (const pkg of metadata.packages.filter(pkg => pkg.name.startsWith("flat-rpc"))) {
    assert.equal(pkg.source, null, pkg.name + " must resolve to an extracted crate");
    assert.equal(pkg.version, version);
  }
  run("cargo", "build", "--quiet", "--locked");
}

async function bundle(contents, format) {
  const result = await build({ stdin: { contents, resolveDir: cwd }, bundle: true, format, write: false });
  return result.outputFiles[0].text;
}

async function serve(host, origin, test) {
  if (host === "workers") {
    const script = await bundle(`
      import { rpc } from "./service.mjs";
      import { createUpgradeHandler } from "flat-rpc/workers";
      export default { fetch: createUpgradeHandler(rpc, {
        origins: [${JSON.stringify(origin)}], allowMissingOrigin: true,
      }) };`, "esm");
    const runtime = new Miniflare(convertV4MiniflareOptions({
      modules: true, script, compatibilityDate: "2026-07-30", host: "127.0.0.1",
    }));
    try {
      await test((await runtime.ready).port);
    } finally {
      await runtime.dispose();
    }
    return;
  }
  const commands = {
    rust: ["target/debug/matrix", "serve", new URL(origin).port],
    node: [process.execPath, "host.mjs", origin],
    bun: ["bun", "--no-install", "host.mjs", origin],
    deno: ["deno", "run", "--cached-only", "--node-modules-dir=manual",
      "--allow-net=127.0.0.1", "host.mjs", origin],
  };
  const [cmd, ...args] = commands[host];
  const child = spawn(cmd, args, { cwd, stdio: ["ignore", "pipe", "inherit"] });
  try {
    const [port] = await Promise.race([
      once(createInterface({ input: child.stdout }), "line", { signal: AbortSignal.timeout(15000) }),
      once(child, "exit").then(() => { throw Error(host + " stopped"); }),
    ]);
    assert.match(port, /^\d+$/);
    await test(port);
  } finally {
    child.kill();
  }
}

async function matrix() {
  const { check } = await import(pathToFileURL(join(cwd, "check.mjs")));
  const script = await bundle('import { check } from "./check.mjs"; globalThis.check = check;', "iife");
  const http = createServer((_, res) => res.end("<!doctype html>"));
  http.listen(0, "127.0.0.1");
  await once(http, "listening");
  const origin = "http://127.0.0.1:" + http.address().port;
  const browsers = [];
  const pages = new Map();
  try {
    for (const engine of [chromium, firefox, webkit]) {
      const browser = await engine.launch();
      browsers.push(browser);
      console.log(engine.name(), browser.version());
      const page = await browser.newPage();
      await page.goto(origin);
      await page.evaluate(script);
      pages.set(engine.name(), page);
    }
    for (const host of ["rust", "node", "bun", "deno", "workers"]) {
      console.log("Testing", host);
      await serve(host, origin, async port => {
        const url = "ws://127.0.0.1:" + port;
        const rust = token => promisify(execFile)("target/debug/matrix", [port, "create", "rust", "café 📝"],
          { cwd, env: { ...process.env, NOTES_TOKEN: token }, timeout: 10000 });
        await assert.rejects(rust("invalid"), /Sign in/);
        assert.equal((await rust("ada-demo")).stdout, "rust\tcafé 📝\n");
        await check(url, "node");
        for (const [engine, page] of pages) {
          await page.evaluate(([url, key]) => globalThis.check(url, key), [url, engine]);
        }
      });
    }
  } finally {
    http.close();
    await Promise.all(browsers.map(browser => browser.close()));
  }
}

try {
  prepare();
  await matrix();
  console.log("Verified five responders with Rust, Node, Chromium, Firefox and WebKit callers");
} finally {
  rmSync(cwd, { recursive: true, force: true });
}
