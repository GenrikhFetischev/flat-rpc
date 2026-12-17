import { createServer } from "node:http";
import { spawn, execFileSync } from "node:child_process";
import { once } from "node:events";
import { createInterface } from "node:readline";
import { cpus, platform, release, arch } from "node:os";
import { writeFileSync, readFileSync, existsSync } from "node:fs";
import { build, version } from "esbuild";
import { chromium } from "playwright";

const formats = ["json", "raw", "rpc"];
async function bundle(entry) {
  const result = await build({ entryPoints: ["perf/" + entry], bundle: true, minify: true,
    write: false, platform: "browser", globalName: "bench" });
  return result.outputFiles[0];
}
const sizes = {};
for (const format of formats) sizes[format] = (await bundle(format + ".ts")).contents.length;
const script = await bundle("browser.mjs");
const host = createServer((_, res) => {
  res.writeHead(200, { "Content-Type": "text/html", "Cross-Origin-Opener-Policy": "same-origin",
    "Cross-Origin-Embedder-Policy": "require-corp" });
  res.end("<title>Bench</title>");
});
host.listen(0, "127.0.0.1");
await once(host, "listening");
const origin = "http://127.0.0.1:" + host.address().port;
const server = spawn("./target/release/examples/benchmark", [origin], {stdio: ["ignore", "pipe", "inherit"]});
const lines = createInterface({input: server.stdout});
let browser;
try {
  const [addresses] = await Promise.race([once(lines, "line"), once(server, "exit").then(() => {
    throw Error("listener exited");
  })]);
  const [raw, rpc] = addresses.split(" ");
  browser = await chromium.launch({channel: process.env.BROWSER_CHANNEL});
  const page = await browser.newPage();
  await page.goto(origin);
  await page.addScriptTag({content: script.text});
  const watchdog = setTimeout(() => browser.close(), 120000);
  watchdog.unref();
  const result = {
    environment: { cpu: cpus()[0].model, cores: cpus().length, os: [platform(), release(), arch()],
      isolated: await page.evaluate(() => crossOriginIsolated), browser: browser.version(), node: process.version, esbuild: version,
      rust: execFileSync("rustc", ["--version"], {encoding:"utf8"}).trim() },
    sizes, load: await page.evaluate(addr => bench.load(addr), rpc), runs: [],
  };
  console.log("load", result.load.calls, result.load.failures, result.load.latencyMs);
  for (let round = 0; round < 3; round++) {
    for (const shape of ["small", "nested", "large"]) {
      for (let i = 0; i < formats.length; i++) {
        const format = formats[(i + round) % formats.length];
        const row = await page.evaluate(args => bench.run(...args), [format === "rpc" ? rpc : raw, format, shape]);
        result.runs.push(row);
      }
    }
  }
  writeFileSync("target/performance.json", JSON.stringify(result));
  const baseline = "perf/baseline.json";
  const previous = existsSync(baseline) && JSON.parse(readFileSync(baseline));
  function median(data, format, shape) {
    return data.runs.filter(r => r.format === format && r.shape === shape)
      .map(r => r.callsPerSec).sort((a,b) => a-b)[1];
  }
  console.log("Median calls/s and delta vs checked-in machine (informational)");
  for (const shape of ["small", "nested", "large"]) {
    for (const format of formats) {
      const current = median(result, format, shape);
      const delta = previous ? (100 * (current / median(previous, format, shape) - 1)).toFixed(1) + "%" : "";
      console.log(shape, format, Math.round(current), delta);
    }
  }
} finally {
  host.close();
  server.kill();
  lines.close();
  await browser?.close();
}
