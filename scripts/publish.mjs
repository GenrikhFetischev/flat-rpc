import { execFileSync } from "node:child_process";
import { readFileSync } from "node:fs";
import { setTimeout } from "node:timers/promises";
import { createHash } from "node:crypto";

async function inspect({ version, names, read, request, sleep }) {
  async function lookup(url) {
    for (let attempt = 0; ; attempt++) {
      const response = await request(url);
      if ([200, 404].includes(response.status)) return response;
      const retry = response.headers.get("retry-after");
      if (response.status === 429 && attempt < 3) {
        const delay = !retry ? 10000 * 2 ** attempt
          : /^\d+$/.test(retry) ? Number(retry) * 1000 : Date.parse(retry) - Date.now();
        if (Number.isFinite(delay) && delay <= 120000) {
          await sleep(Math.max(1000, delay));
          continue;
        }
      }
      throw Error(`${url}: HTTP ${response.status}, Retry-After: ${retry}`);
    }
  }

  const tarball = `./flat-rpc-${version}.tgz`;
  const missingCrates = [];
  for (const name of names) {
    const bytes = read(`target/reference/${name}-${version}.crate`);
    const digest = createHash("sha256").update(bytes).digest("hex");
    const response = await lookup(`https://index.crates.io/fl/at/${name}`);
    const entry = response.status === 404 ? undefined :
      (await response.text()).trim().split("\n").map(line => JSON.parse(line)).find(item => item.vers === version);
    if (!entry) missingCrates.push(name);
    else if (entry.cksum !== digest || entry.name !== name || entry.yanked) throw Error("Conflict: " + name);
  }
  const integrity = "sha512-" + createHash("sha512").update(read(tarball)).digest("base64");
  const response = await lookup(`https://registry.npmjs.org/flat-rpc/${version}`);
  if (response.status !== 404) {
    const entry = await response.json();
    if (entry.name !== "flat-rpc" || entry.version !== version || entry.dist?.integrity !== integrity)
      throw Error("Conflict: npm flat-rpc");
  }
  return { missingCrates, npmMissing: response.status === 404, tarball };
}

async function verify(options, includeNpm) {
  // npm may process an accepted upload for several minutes. Only retry reads.
  const retries = includeNpm ? 18 : 5;
  for (let attempt = 0; ; attempt++) {
    const snapshot = await inspect(options);
    const missing = [...snapshot.missingCrates];
    if (includeNpm && snapshot.npmMissing) missing.push("npm flat-rpc");
    if (!missing.length) return snapshot;
    if (attempt === retries) throw Error("Missing packages: " + missing.join(", "));
    await options.sleep(Math.min(5000 * 2 ** attempt, includeNpm ? 60000 : 80000));
  }
}

export async function publish(options, phase) {
  const { run, channel } = options;
  if (phase === "cargo") {
    const { missingCrates } = await inspect(options);
    if (missingCrates.length) {
      run("cargo", ["publish", "--locked", ...missingCrates.flatMap(name => ["-p", name])]);
    }
    return verify(options, false);
  }
  if (phase !== "npm") throw Error("Unknown registry");
  const { npmMissing, tarball } = await verify(options, false);
  if (npmMissing) {
    run("npm", ["publish", tarball, "--ignore-scripts", "--access", "public", "--provenance", "--tag", channel]);
  }
  await verify(options, true);
}

if (import.meta.main) {
  const phase = process.argv[2];
  if (!["cargo", "npm"].includes(phase) || process.env.GITHUB_EVENT_NAME !== "release")
    throw Error("Expected a registry phase in the release workflow");
  const { version } = JSON.parse(readFileSync("packages/flat-rpc/package.json"));
  const { packages } = JSON.parse(execFileSync("cargo", ["metadata", "--locked", "--no-deps", "--format-version", "1"]));
  if (!packages.length || packages.some(pkg => pkg.version !== version || !pkg.name.startsWith("flat-rpc")))
    throw Error("Expected coordinated flat-rpc versions");
  await publish({
    version, names: packages.map(pkg => pkg.name), channel: process.env.CHANNEL,
    read: readFileSync, sleep: setTimeout,
    request: url => fetch(url, { cache: "no-store", signal: AbortSignal.timeout(30000) }),
    run: (bin, args) => execFileSync(bin, args, { stdio: "inherit" }),
  }, phase);
}
