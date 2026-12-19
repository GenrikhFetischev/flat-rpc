---
title: Run Echo on four hosts
---

Finish the [TypeScript caller and responder tutorial](./next.md#typescript-caller-and-typescript-responder) first. Open two terminals in `echo-ts-ts`. Save the shared service and the files for your chosen host in that directory. Use Node.js 24 or 26 for this walkthrough. The alternative hosts in CI use Bun 1.4.5, Deno 2.9.9 and local Cloudflare Workers.

## Share a service

Use the bindings compiled by `flat-rpc verify`. Each host below supplies the WebSocket lifecycle. The same handler answers every call.

```service.mjs
import { createServer } from "flat-rpc/server";
import { EchoService } from "./dist/bindings/rpc.js";

export const rpc = createServer().register(EchoService, {
  say: message => message,
});
export const options = { origins: [], allowMissingOrigin: true };
```

These examples bind to loopback and accept the Node caller without an Origin header. For browser access, list exact trusted origins and authenticate the peer before admitting calls.

## Node.js

The Node adapter uses the `ws` dependency installed by the scaffold. Port zero asks the OS for a free port.

```node.mjs
import { createNodeServer } from "flat-rpc/node";
import { rpc, options } from "./service.mjs";

const host = createNodeServer(rpc, options);
host.listen(0, "127.0.0.1", () => {
  console.log("ws://127.0.0.1:" + host.address().port);
});
```

```Node.js
node node.mjs
```

## Bun

Pass the adapter's fetch and WebSocket callbacks to Bun's listener. Use the already installed modules.

```bun.mjs
import { createBunAdapter } from "flat-rpc/bun";
import { rpc, options } from "./service.mjs";

const host = Bun.serve({
  hostname: "127.0.0.1", port: 0,
  ...createBunAdapter(rpc, options),
});
console.log("ws://127.0.0.1:" + host.port);
```

```Bun
bun --no-install bun.mjs
```

## Deno

Use the local npm installation and grant network access only to loopback. Deno owns the listener and calls the upgrade handler.

```deno.mjs
import { createUpgradeHandler } from "flat-rpc/deno";
import { rpc, options } from "./service.mjs";

Deno.serve({
  hostname: "127.0.0.1", port: 0,
  onListen: ({ port }) => console.log("ws://127.0.0.1:" + port),
}, createUpgradeHandler(rpc, options));
```

```Deno
deno run --cached-only --node-modules-dir=manual --allow-net=127.0.0.1 deno.mjs
```

## Cloudflare Workers

Export a fetch handler. To exercise the Worker locally, bundle its imports with esbuild and serve it with Miniflare.

```worker.mjs
import { createUpgradeHandler } from "flat-rpc/workers";
import { rpc, options } from "./service.mjs";

export default { fetch: createUpgradeHandler(rpc, options) };
```

```Install local Workers tools
npm install --install-links --save-dev esbuild@0.28.2 miniflare@5.20261216.0
```

```local.mjs
import { build } from "esbuild";
import { Miniflare, convertV4MiniflareOptions } from "miniflare";

const result = await build({
  entryPoints: ["worker.mjs"], bundle: true, format: "esm", write: false,
});
const runtime = new Miniflare(convertV4MiniflareOptions({
  modules: true, script: result.outputFiles[0].text,
  compatibilityDate: "2026-07-30", host: "127.0.0.1",
}));
console.log("ws://127.0.0.1:" + (await runtime.ready).port);
process.once("SIGINT", () => runtime.dispose());
process.once("SIGTERM", () => runtime.dispose());
```

```Workers
node local.mjs
```

## Send a call

In the second terminal replace `PORT` with the number printed by the host. The generated caller opens a WebSocket, checks the reply and closes the connection.

```Send a call
node dist/caller.js ws://127.0.0.1:PORT
```

Expect `hello`. Stop the host with Ctrl+C before switching adapters. If the bindings are missing, run `flat-rpc verify` again in the application directory.
