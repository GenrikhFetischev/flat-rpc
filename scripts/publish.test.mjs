import { test } from "node:test";
import assert from "node:assert/strict";
import { createHash } from "node:crypto";
import { publish } from "./publish.mjs";

const version = "1.0.0-alpha.1";
const names = ["flat-rpc-core", "flat-rpc-server"];
const checksum = createHash("sha256").update("crate").digest("hex");
const integrity = "sha512-" + createHash("sha512").update("npm").digest("base64");

async function release(options) {
  await publish(options, "cargo");
  await publish(options, "npm");
}

function rehearsal(existing) {
  const commands = [];
  const registry = new Map(existing);
  const options = {
    version, names, channel: "next",
    read: path => Buffer.from(path.endsWith(".crate") ? "crate" : "npm"),
    request: async url => {
      const name = url.startsWith("https://index.crates.io/") ? url.split("/").at(-1) : "npm";
      if (!registry.has(name)) return new Response(null, { status: 404 });
      const digest = registry.get(name);
      return Response.json(name === "npm"
        ? { name: "flat-rpc", version, dist: { integrity: digest } }
        : { name, vers: version, cksum: digest, yanked: false });
    },
    run: (bin, args) => {
      commands.push([bin, ...args]);
      if (bin === "npm") registry.set("npm", integrity);
      else registry.set(args.at(-1), checksum);
    },
  };
  return { options, commands, registry };
}

test("resume only missing packages across both registries", async () => {
  const { options, commands } = rehearsal([[names[0], checksum]]);
  await release(options);
  assert.deepEqual(commands, [
    ["cargo", "publish", "--locked", "-p", "flat-rpc-server"],
    ["npm", "publish", "./flat-rpc-1.0.0-alpha.1.tgz", "--ignore-scripts", "--access", "public", "--provenance", "--tag", "next"],
  ]);
  await release(options);
  assert.equal(commands.length, 2);
});

test("conflicts in either registry block all uploads", async () => {
  for (const name of ["npm", names[1]]) {
    const { options, commands } = rehearsal([[name, "different"]]);
    await assert.rejects(release(options), /Conflict/);
    assert.deepEqual(commands, []);
  }
});

test("honor Retry-After before reading the registry again", async () => {
  const { options, commands } = rehearsal([[names[0], checksum], [names[1], checksum], ["npm", integrity]]);
  const request = options.request;
  const delays = [];
  options.sleep = async ms => delays.push(ms);
  options.request = async url => delays.length ? request(url)
    : new Response(null, { status: 429, headers: { "Retry-After": "42" } });
  await release(options);
  assert.deepEqual(delays, [42000]);
  assert.deepEqual(commands, []);
});

test("verify the whole set again without replaying uploads", async () => {
  const { options, registry } = rehearsal([[names[0], checksum]]);
  const run = options.run;
  options.run = (...args) => {
    run(...args);
    registry.set(names[0], "changed");
  };
  await assert.rejects(release(options), /Conflict/);
});

test("slow npm processing completes without a second upload", async () => {
  const { options, commands, registry } = rehearsal(names.map(name => [name, checksum]));
  let elapsed = 0;
  options.run = bin => commands.push(bin);
  options.sleep = async ms => {
    elapsed += ms;
    if (elapsed >= 600_000) registry.set("npm", integrity);
  };
  await release(options);
  assert.deepEqual(commands, ["npm"]);
});

test("invisible uploads time out without publishing twice", async () => {
  const { options } = rehearsal(names.map(name => [name, checksum]));
  let calls = 0;
  options.run = () => calls++;
  options.sleep = async () => {};
  await assert.rejects(release(options), /Missing.*npm/);
  assert.equal(calls, 1);
});

test("an interrupted workspace upload resumes from the visible subset", async () => {
  const { options, commands, registry } = rehearsal([]);
  const run = options.run;
  options.run = (bin, args) => {
    commands.push([bin, ...args]);
    registry.set(names[0], checksum);
    throw Error("429 Too Many Requests");
  };
  await assert.rejects(release(options), /429/);
  assert.equal(commands.length, 1);
  options.run = run;
  await release(options);
  assert.deepEqual(commands.slice(1).map(cmd => [cmd[0], cmd.at(-1)]), [
    ["cargo", names[1]], ["npm", "next"],
  ]);
});

test("npm publication rechecks registry state after waiting for Cargo visibility", async () => {
  const { options, commands, registry } = rehearsal([[names[0], checksum]]);
  options.sleep = async () => {
    registry.set(names[1], checksum);
    registry.set("npm", integrity);
  };
  await publish(options, "npm");
  assert.deepEqual(commands, []);
});
