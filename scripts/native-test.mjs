import assert from "node:assert/strict";
import { execFile, execFileSync } from "node:child_process";
import { createHash } from "node:crypto";
import { mkdtempSync, readFileSync, writeFileSync, cpSync, rmSync, renameSync, symlinkSync } from "node:fs";
import { createServer } from "node:http";
import { once } from "node:events";
import { tmpdir } from "node:os";
import { join, resolve } from "node:path";
import { promisify } from "node:util";

const { version } = JSON.parse(readFileSync("packages/flat-rpc/package.json"));
const dir = resolve(process.argv[2]);
const host = process.platform + "-" + process.arch;
const name = "@genrikh/flat-rpc-cli-" + host;
const windows = process.platform === "win32";

// Only the launcher is installed explicitly. Serve its optional dependency from
// a local registry so the package need not exist on npm yet.
async function install(cwd) {
  const tarball = readFileSync(join(dir, "genrikh-flat-rpc-cli-" + host + "-" + version + ".tgz"));
  const integrity = "sha512-" + createHash("sha512").update(tarball).digest("base64");
  const registry = createServer((req, res) => {
    if (req.url === "/platform.tgz") return res.end(tarball);
    if (decodeURIComponent(req.url) !== "/" + name) return res.writeHead(404).end();
    const dist = { integrity, tarball: url + "/platform.tgz" };
    res.setHeader("Content-Type", "application/json");
    res.end(JSON.stringify({ name, "dist-tags": { latest: version },
      versions: { [version]: { name, version, dist } } }));
  });
  registry.listen(0, "127.0.0.1");
  await once(registry, "listening");
  const url = "http://127.0.0.1:" + registry.address().port;
  try {
    writeFileSync(join(cwd, "package.json"), "{}");
    const launcher = "genrikh-flat-rpc-cli-" + version + ".tgz";
    cpSync(join(dir, launcher), join(cwd, launcher));
    await promisify(execFile)(windows ? "npm.cmd" : "npm", [
      "install", "--ignore-scripts", "--no-audit", "--no-fund", "--cache=./cache",
      "--registry=" + url, "./" + launcher,
    ], { cwd, shell: windows });
  } finally {
    registry.close();
  }
}

function exercise(cwd) {
  const env = { ...process.env, HOME: cwd, CARGO_HOME: cwd, XDG_CACHE_HOME: cwd };
  for (const key of Object.keys(env)) {
    if (["PATH", "FLATC", "FLAT_RPC_CLI"].includes(key.toUpperCase())) delete env[key];
  }
  // Restrict PATH to Node. Exercise the actual npm bin link without Cargo, curl or flatc.
  cpSync(process.execPath, join(cwd, windows ? "node.exe" : "node"));
  env.PATH = cwd;
  const bin = windows ? "node_modules\\.bin\\flat-rpc-cli.cmd" : "./node_modules/.bin/flat-rpc-cli";
  const cli = (...args) => execFileSync(bin, args, { cwd, env, shell: windows, encoding: "utf8", stdio: "pipe" });
  const compiler = cli("flatc").trim();
  assert.ok(compiler.includes("flat-rpc-cli-" + host), compiler);
  cpSync("examples/notes/schema.fbs", join(cwd, "schema.fbs"));
  cli("generate", "schema.fbs", "--ts", "out");
  cli("generate", "schema.fbs", "--ts", "out", "--check", "--offline");
  // JavaScript emit needs curl once to fetch the pinned TypeScript archive
  // and tar to extract it on every run. Still exclude Cargo and system flatc.
  if (windows) env.PATH += ";" + join(process.env.SystemRoot, "System32");
  else for (const tool of ["curl", "tar", "gzip"]) symlinkSync("/usr/bin/" + tool, join(cwd, tool));
  const emit = ["generate", "schema.fbs", "--rust", "rust", "--js", "js",
    "--rust-role", "both", "--js-role", "both", "--cache-dir", "compiler-cache"];
  cli(...emit);
  cli(...emit, "--check", "--offline");
  cli("init", "demo", "--caller", "rust", "--responder", "typescript", "--transport", "websocket");
  assert.match(readFileSync(join(cwd, "demo", "flat-rpc.toml"), "utf8"), /schema\.fbs/);
  const platform = join(cwd, "node_modules", name);
  for (const tool of ["flatc", "flat-rpc"]) {
    const file = join(platform, tool + (windows ? ".exe" : ""));
    renameSync(file, file + ".original");
    writeFileSync(file, "corrupt");
    assert.throws(() => cli("flatc"), /SHA-256 mismatch/);
    renameSync(file + ".original", file);
  }
  renameSync(platform, join(cwd, "override"));
  assert.throws(() => cli("flatc"), /include=optional/);
  env.FLAT_RPC_CLI = join(cwd, "override", windows ? "flat-rpc.exe" : "flat-rpc");
  env.FLATC = join(cwd, "override", windows ? "flatc.exe" : "flatc");
  assert.ok(cli("flatc").includes("override"));
}

const cwd = mkdtempSync(join(tmpdir(), "flat rpc "));
try {
  await install(cwd);
  exercise(cwd);
  console.log("Verified npm launcher on " + host);
} finally {
  rmSync(cwd, { recursive: true, force: true, maxRetries: 3 });
}
