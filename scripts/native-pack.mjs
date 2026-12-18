import { execFileSync } from "node:child_process";
import { createHash } from "node:crypto";
import { chmodSync, copyFileSync, mkdirSync, mkdtempSync, readFileSync, rmSync, writeFileSync } from "node:fs";
import { join, resolve } from "node:path";
import { tmpdir } from "node:os";

const targets = ["darwin-arm64", "darwin-x64", "linux-arm64", "linux-x64", "win32-x64"];
const host = process.platform + "-" + process.arch;
const { version, license, repository } = JSON.parse(readFileSync("packages/flat-rpc/package.json"));
const name = "@genrikh/flat-rpc-cli";
const [kind, ...args] = process.argv.slice(2);
const platform = kind === "platform";
if (!(platform && args.length === 3 || kind === "launcher" &&
    (args.length === 1 || args.length === 2 && args[1] === "--fixture"))) {
  throw Error("Expected platform <cli> <flatc> <dir> or launcher <dir> [--fixture]");
}
const out = resolve(args[platform ? 2 : 0]);
mkdirSync(out, { recursive: true });
const staging = mkdtempSync(join(tmpdir(), "flat-rpc-pack-"));
const json = (file, value) => writeFileSync(file, JSON.stringify(value, null, 2) + "\n");
const pkg = { name, version, license, repository: { ...repository, directory: "packages/flat-rpc-cli" },
  publishConfig: { access: "public" } };
try {
  for (const file of ["LICENSE-MIT", "LICENSE-APACHE"]) copyFileSync(file, join(staging, file));
  if (platform) {
    for (const file of ["flatc-NOTICE.txt", "flatc-LICENSE.txt"]) {
      copyFileSync(join("scripts", file), join(staging, file));
    }
    copyFileSync("target/rust-notices.txt", join(staging, "rust-notices.txt"));
    if (!targets.includes(host)) throw Error("Unsupported platform " + host);
    pkg.name += "-" + host;
    pkg.os = [process.platform];
    pkg.cpu = [process.arch];
    const hashes = {};
    for (const [command, source] of [["flat-rpc", args[0]], ["flatc", args[1]]]) {
      const file = command + (process.platform === "win32" ? ".exe" : "");
      const path = join(staging, file);
      copyFileSync(source, path);
      chmodSync(path, 0o755);
      hashes[file] = createHash("sha256").update(readFileSync(path)).digest("hex");
    }
    const output = (cmd, ...args) => execFileSync(cmd, args, { encoding: "utf8" }).trim();
    const provenance = {
      commit: output("git", "rev-parse", "HEAD"),
      target: host,
      node: process.version,
      rustc: output("rustc", "-vV"),
      flatc: output(resolve(args[1]), "--version"),
      compilerSource: host === "linux-arm64"
        ? "https://github.com/google/flatbuffers/commit/2dd7856f43061de02fae4f41470149fe108dd1b8"
        : "https://github.com/google/flatbuffers/releases/tag/v26.12.11",
      run: process.env.GITHUB_RUN_ID,
      attempt: process.env.GITHUB_RUN_ATTEMPT,
    };
    json(join(out, host + ".json"), { name: pkg.name, version, hashes, provenance });
  } else {
    if (args[1] === "--fixture") pkg.private = true;
    pkg.bin = { "flat-rpc-cli": "cli.mjs" };
    pkg.optionalDependencies = {};
    const checksums = {};
    for (const target of args[1] ? [host] : targets) {
      const entry = JSON.parse(readFileSync(join(out, target + ".json")));
      if (entry.name !== name + "-" + target || entry.version !== version) throw Error("Wrong artifact for " + target);
      const suffix = target.startsWith("win32-") ? ".exe" : "";
      for (const tool of ["flatc", "flat-rpc"]) {
        if (!/^[a-f0-9]{64}$/.test(entry.hashes?.[tool + suffix])) throw Error("Invalid " + tool + " checksum for " + target);
      }
      pkg.optionalDependencies[entry.name] = version;
      checksums[target] = entry.hashes;
    }
    json(join(staging, "checksums.json"), checksums);
    copyFileSync("packages/flat-rpc-cli/cli.mjs", join(staging, "cli.mjs"));
  }
  json(join(staging, "package.json"), pkg);
  execFileSync(process.platform === "win32" ? "npm.cmd" : "npm", ["pack", "--ignore-scripts"],
    { cwd: staging, stdio: "inherit", shell: process.platform === "win32" });
  const tarball = pkg.name.slice(1).replace("/", "-") + "-" + version + ".tgz";
  copyFileSync(join(staging, tarball), join(out, tarball));
} finally {
  rmSync(staging, { recursive: true, force: true });
}
