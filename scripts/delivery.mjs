import assert from "node:assert/strict";
import { execFileSync } from "node:child_process";
import { createHash } from "node:crypto";
import { copyFileSync, readFileSync, writeFileSync } from "node:fs";
import { packageChannel } from "./release.mjs";

export function cargoOrder(packages, version) {
  const pending = new Map(packages.map(pkg => [pkg.name, pkg]));
  const order = [];
  for (const pkg of packages) {
    assert.equal(pkg.version, version, pkg.name + " version");
    for (const dep of pkg.dependencies.filter(d => d.path)) {
      assert.ok(pending.has(dep.name), "Missing dependency " + dep.name);
      assert.equal(dep.req, "=" + version, dep.name + " version pin");
    }
  }
  while (pending.size) {
    const next = [...pending.values()].find(pkg =>
      !pkg.dependencies.some(dep => dep.path && pending.has(dep.name)));
    assert.ok(next, "Cargo dependency cycle");
    order.push(next.name);
    pending.delete(next.name);
  }
  return order;
}

export function remaining(plan, registry) {
  return plan.filter(({ file, sha256, integrity }) => {
    if (!registry.has(file)) return true;
    assert.equal(registry.get(file), integrity ?? sha256, "Checksum conflict for " + file);
    return false;
  });
}

const dir = "target/delivery/";
const launcher = "@genrikh/flat-rpc-cli";
const targets = ["darwin-arm64", "darwin-x64", "linux-arm64", "linux-x64", "win32-x64"];
const digest = bytes => createHash("sha256").update(bytes).digest("hex");
const json = file => JSON.parse(readFileSync(file));
const entry = (file, path) => execFileSync("tar", ["-xOzf", dir + file, path], { maxBuffer: 128 << 20 });

function verifyText(bytes, path) {
  const normalize = value => value.toString().replaceAll("\r\n", "\n");
  assert.equal(digest(normalize(bytes)), digest(normalize(readFileSync(path))), path);
}

function inspectNpm(name, version) {
  const file = name.replace("@", "").replace("/", "-") + "-" + version + ".tgz";
  const read = path => entry(file, "package/" + path);
  const pkg = JSON.parse(read("package.json"));
  assert.equal(pkg.name, name);
  assert.equal(pkg.version, version);
  assert.ok(!pkg.private, "Private fixture " + name);
  for (const license of ["LICENSE-MIT", "LICENSE-APACHE"]) {
    verifyText(read(license), license);
  }
  return { file, pkg, read };
}

function inspectPlatforms(version, commit) {
  const optional = {};
  const checksums = {};
  const archives = [];
  for (const target of targets) {
    const name = launcher + "-" + target;
    const { file, pkg, read } = inspectNpm(name, version);
    const [os, arch] = target.split("-");
    assert.deepEqual(pkg.os, [os]);
    assert.deepEqual(pkg.cpu, [arch]);
    const metadata = json(dir + target + ".json");
    assert.equal(metadata.name, name);
    assert.equal(metadata.version, version);
    const build = metadata.provenance;
    assert.equal(build.commit, commit);
    assert.equal(build.target, target);
    assert.equal(build.flatc, "flatc version 26.12.11");
    assert.equal(build.compilerSource, "https://github.com/google/flatbuffers/" +
      (target === "linux-arm64" ? "commit/2dd7856f43061de02fae4f41470149fe108dd1b8" : "releases/tag/v26.12.11"));
    assert.match(build.rustc, /^rustc /);
    assert.equal(build.node, process.version);
    for (const notice of ["flatc-NOTICE.txt", "flatc-LICENSE.txt"]) {
      verifyText(read(notice), "scripts/" + notice);
    }
    verifyText(read("rust-notices.txt"), "target/rust-notices.txt");
    const hashes = {};
    for (const tool of ["flat-rpc", "flatc"]) {
      const binary = tool + (os === "win32" ? ".exe" : "");
      hashes[binary] = digest(read(binary));
    }
    assert.deepEqual(metadata.hashes, hashes, target);
    checksums[target] = hashes;
    optional[name] = version;
    archives.push({ name, file });
  }
  const { file, pkg, read } = inspectNpm(launcher, version);
  assert.deepEqual(pkg.optionalDependencies, optional);
  assert.deepEqual(JSON.parse(read("checksums.json")), checksums);
  assert.equal(pkg.bin["flat-rpc-cli"], "cli.mjs");
  assert.deepEqual(read("cli.mjs"), readFileSync("packages/flat-rpc-cli/cli.mjs"));
  return [...archives, { name: launcher, file }];
}

function rehearse() {
  const { version, name } = json("packages/flat-rpc/package.json");
  const channel = packageChannel(version);
  const commit = execFileSync("git", ["rev-parse", "HEAD"], { encoding: "utf8" }).trim();
  const { packages } = JSON.parse(execFileSync("cargo",
    ["metadata", "--locked", "--format-version", "1", "--no-deps"]));
  const plan = cargoOrder(packages, version).map(name => {
    const base = name + "-" + version;
    const file = base + ".crate";
    copyFileSync("target/package/" + file, dir + file);
    const vcs = JSON.parse(entry(file, base + "/.cargo_vcs_info.json"));
    assert.equal(vcs.git.sha1, commit);
    assert.ok(!vcs.git.dirty);
    const manifest = entry(file, base + "/Cargo.toml").toString().split("[package]")[1].split("\n[")[0];
    assert.equal(/^name = "([^"]+)"/m.exec(manifest)?.[1], name);
    assert.equal(/^version = "([^"]+)"/m.exec(manifest)?.[1], version);
    for (const license of ["LICENSE-MIT", "LICENSE-APACHE"]) {
      assert.deepEqual(entry(file, base + "/" + license), readFileSync(license));
    }
    return { name, file, registry: "crates.io" };
  });
  const runtime = inspectNpm(name, version);
  assert.equal(runtime.pkg.bin["flat-rpc"], "bin/flat-rpc.mjs");
  assert.ok(runtime.read("dist/client.js").length && runtime.read("dist/server.js").length);
  const npm = [{ name, file: runtime.file }, ...inspectPlatforms(version, commit)];
  for (const archive of npm) {
    plan.push({ ...archive, registry: "npm", provenance: "--provenance" });
  }
  for (const item of plan) {
    const bytes = readFileSync(dir + item.file);
    item.sha256 = digest(bytes);
    if (item.registry === "npm") item.integrity = "sha512-" + createHash("sha512").update(bytes).digest("base64");
  }

  // Interrupt after each possible prefix, including all platform uploads.
  const registry = new Map();
  for (const [i, item] of plan.entries()) {
    assert.deepEqual(remaining(plan, registry), plan.slice(i));
    registry.set(item.file, item.integrity ?? item.sha256);
  }
  assert.deepEqual(remaining(plan, registry), []);
  registry.set(plan[0].file, "conflict");
  assert.throws(() => remaining(plan, registry), /Checksum conflict/);

  // The workspace Cargo dry run runs in the packages job. npm provenance
  // requires a trusted release identity and is only requested on real uploads.
  for (const { file } of npm) {
    execFileSync("npm", ["publish", "--dry-run", "--offline", "--ignore-scripts", "--access", "public",
      "--tag", channel, "./" + dir + file], { stdio: "inherit" });
  }
  writeFileSync(dir + "SHA256SUMS", plan.map(p => p.sha256 + "  " + p.file + "\n").join(""));
  writeFileSync(dir + "plan.json", JSON.stringify({ version, commit, channel, packages: plan }, null, 2) + "\n");
}

if (import.meta.main) rehearse();
