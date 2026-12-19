import assert from "node:assert/strict";
import { execFileSync, spawnSync } from "node:child_process";
import { mkdtempSync, readdirSync, readFileSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { join, relative, resolve, sep } from "node:path";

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
  // A scaffold needs only its schema, configuration and application sources.
  const files = ["schema.fbs", "flat-rpc.toml"];
  if ([caller, responder].includes("rust")) files.push("Cargo.toml", "src/lib.rs");
  if ([caller, responder].includes("typescript")) files.push("package.json");
  function entry(language, name) {
    files.push(language === "rust" ? `src/bin/${name}.rs` : `${name}.ts`);
  }
  if (transport === "in-memory") {
    entry(caller, "memory");
  } else {
    entry(caller, "caller");
    entry(responder, "responder");
  }
  const actual = readdirSync(cwd, { recursive: true, withFileTypes: true })
    .filter(item => item.isFile())
    .map(item => relative(cwd, join(item.parentPath, item.name)).split(sep).join("/"));
  assert.deepEqual(actual.sort(), files.sort());

  const options = {
    cwd, timeout: 120000, encoding: "utf8",
    env: {
      ...process.env,
      npm_config_audit: "false",
    },
  };
  assert.match(execFileSync(cli, ["verify"], options), /^hello$/m);
  const rustWebsocket = transport === "websocket" && caller === "rust" && responder === "rust";
  if (rustWebsocket) {
    // The responder can keep writing to stdout after announcing its address.
    const path = join(cwd, "src/bin/responder.rs");
    const source = readFileSync(path, "utf8");
    writeFileSync(path, source.replace(
      "let (stream, _)",
      'println!("{}", "x".repeat(128 * 1024));\n    let (stream, _)',
    ));
  }
  if (transport === "in-memory" || rustWebsocket) {
    const report = execFileSync(cli, ["verify", "--json"], options);
    assert.deepEqual(JSON.parse(report), { success: true, diagnostics: [] });
  }
  if (transport === "in-memory" && caller === "typescript") {
    // Verification should also type-check standalone files added to the scaffold.
    writeFileSync(join(cwd, "extra.ts"), 'const answer: number = "hello";\n');
    const result = spawnSync(cli, ["verify", "--json"], options);
    assert.equal(result.status, 1, result.error?.message ?? result.stderr);
    assert.equal(JSON.parse(result.stdout).success, false);
    assert.match(result.stderr, /extra\.ts.*TS2322/);
  }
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
