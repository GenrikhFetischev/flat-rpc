#!/usr/bin/env node
import { spawnSync } from "node:child_process";
import { createHash } from "node:crypto";
import { readFileSync } from "node:fs";
import { createRequire } from "node:module";
import { dirname, join } from "node:path";

function executable(tool) {
  const host = process.platform + "-" + process.arch;
  const name = "@genrikh/flat-rpc-cli-" + host;
  const file = tool + (process.platform === "win32" ? ".exe" : "");
  const hashes = JSON.parse(readFileSync(new URL("./checksums.json", import.meta.url)));
  if (!hashes[host]) throw Error("Unsupported platform " + host + ". Set FLAT_RPC_CLI to a local executable.");
  let manifest;
  try {
    manifest = createRequire(import.meta.url).resolve(name + "/package.json");
  } catch (cause) {
    throw Error("Missing " + name + ". Reinstall with npm install --include=optional.", { cause });
  }
  const path = join(dirname(manifest), file);
  const digest = createHash("sha256").update(readFileSync(path)).digest("hex");
  if (digest !== hashes[host][file]) throw Error("SHA-256 mismatch for " + path);
  return path;
}

try {
  const env = { ...process.env };
  const cli = env.FLAT_RPC_CLI || executable("flat-rpc");
  if (!env.FLAT_RPC_CLI && !env.FLATC) env.FLATC = executable("flatc");
  const result = spawnSync(cli, process.argv.slice(2), { stdio: "inherit", env });
  if (result.error) throw result.error;
  process.exitCode = result.status ?? 1;
} catch (error) {
  console.error("flat-rpc-cli:", error.message);
  process.exitCode = 1;
}
