#!/usr/bin/env node
import { spawnSync } from "node:child_process";
import { join } from "node:path";
import { homedir } from "node:os";

// Never search PATH for our own name: npx places this shim first.
const cli = process.env.FLAT_RPC_CLI || join(process.env.CARGO_HOME || join(homedir(), ".cargo"),
  "bin", process.platform === "win32" ? "flat-rpc.exe" : "flat-rpc");
const result = spawnSync(cli, process.argv.slice(2), { stdio: "inherit" });
if (result.error) {
  console.error("Install flat-rpc-cli with cargo install flat-rpc-cli or set FLAT_RPC_CLI:", result.error.message);
}
process.exitCode = result.status ?? 1;
