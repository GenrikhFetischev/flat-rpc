import process from "node:process";
import { rpc } from "./service.mjs";

const hostname = "127.0.0.1";
const options = { origins: [process.argv[2]], allowMissingOrigin: true };
if (globalThis.Deno) {
  const { createUpgradeHandler } = await import("flat-rpc/deno");
  Deno.serve({ hostname, port: 0, onListen: ({ port }) => console.log(port) },
    createUpgradeHandler(rpc, options));
} else if (globalThis.Bun) {
  const { createBunAdapter } = await import("flat-rpc/bun");
  const host = Bun.serve({ hostname, port: 0, ...createBunAdapter(rpc, options) });
  console.log(host.port);
} else {
  const { createNodeServer } = await import("flat-rpc/node");
  const host = createNodeServer(rpc, options);
  host.listen(0, hostname, () => console.log(host.address().port));
}
