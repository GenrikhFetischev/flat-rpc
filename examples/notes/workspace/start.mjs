import { createServer } from "node:http";
import { spawn } from "node:child_process";
import { once } from "node:events";
import { createInterface } from "node:readline";
import { build } from "esbuild";
import { readFileSync } from "node:fs";
let bundle;
const ui = createServer((req, res) => {
  if (req.headers.host !== new URL(origin).host)
    return res.writeHead(403).end();
  if (!bundle) return res.writeHead(503).end();
  const js = req.url === "/app.js";
  res.writeHead(200, {
    "Content-Type": js ? "application/javascript" : "text/html; charset=utf-8",
    "Cache-Control": "no-store",
    "X-Frame-Options": "DENY",
  });
  res.end(
    js ? bundle.outputFiles[0].contents : readFileSync("workspace/index.html"),
  );
});
ui.listen(0, "127.0.0.1");
await once(ui, "listening");
const origin = "http://127.0.0.1:" + ui.address().port;
const host = process.argv[2];
let port;
if (host === "rust") {
  const child = spawn(
    "target/debug/examples/notes",
    ["serve", String(ui.address().port)],
    { stdio: ["ignore", "pipe", "inherit"] },
  );
  process.on("exit", () => child.kill());
  child.on("exit", () => process.exit(1));
  [port] = await once(createInterface({ input: child.stdout }), "line");
} else if (host === "node") {
  await build({
    entryPoints: ["workspace/node.js"],
    bundle: true,
    platform: "node",
    format: "esm",
    packages: "external",
    outfile: "dist/server.mjs",
  });
  const { listen } = await import("../dist/server.mjs");
  port = await listen(origin);
} else throw Error("Choose rust or node");
bundle = await build({
  entryPoints: ["workspace/app.js"],
  bundle: true,
  write: false,
  define: { PORT: String(port), HOST: JSON.stringify(host) },
});
console.log(origin, port);
process.stdin.resume().on("end", () => process.exit());
for (const signal of ["SIGINT", "SIGTERM"])
  process.on(signal, () => process.exit());
