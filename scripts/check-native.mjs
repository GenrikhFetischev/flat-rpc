import { execFileSync } from "node:child_process";
import { copyFileSync, mkdirSync, mkdtempSync, readdirSync, realpathSync } from "node:fs";
import { join, resolve, sep } from "node:path";

const host = process.platform + "-" + process.arch;
if (process.argv[2] !== host) throw Error("Runner does not match target " + process.argv[2]);
const windows = process.platform === "win32";
const cli = resolve("target/release/flat-rpc" + (windows ? ".exe" : ""));
const out = mkdtempSync(resolve("target/native-"));

function compiler() {
  if (host === "linux-arm64") return resolve("target/flatbuffers-build/flatc");
  // Force the CLI through its pinned archive and executable verification path.
  const env = { ...process.env };
  for (const key of Object.keys(env)) {
    if (["FLATC", "PATH"].includes(key.toUpperCase())) delete env[key];
  }
  env.PATH = windows ? join(process.env.SystemRoot, "System32") : "/usr/bin";
  const cache = join(out, "cache");
  const path = execFileSync(cli, ["flatc", "--cache-dir", cache], { env, encoding: "utf8" }).trim();
  if (!realpathSync.native(path).startsWith(realpathSync.native(cache) + sep)) throw Error("Expected pinned flatc");
  return path;
}

const flatc = compiler();
execFileSync(cli, ["flatc", "--flatc", flatc, "--offline"], { stdio: "inherit" });
function run(...args) {
  execFileSync(process.execPath, args, { stdio: "inherit" });
}
run("scripts/notices.mjs");
run("scripts/native-pack.mjs", "platform", cli, flatc, out);
run("scripts/native-pack.mjs", "launcher", out, "--fixture");
run("scripts/native-test.mjs", out);

// Export only the tested platform tarball and metadata. The private fixture
// launcher must never enter the combined rehearsal.
const artifacts = resolve("target/platform", host);
mkdirSync(artifacts, { recursive: true });
for (const file of readdirSync(out)) {
  if (file === host + ".json" || file.startsWith("genrikh-flat-rpc-cli-" + host + "-") && file.endsWith(".tgz")) {
    copyFileSync(join(out, file), join(artifacts, file));
  }
}
