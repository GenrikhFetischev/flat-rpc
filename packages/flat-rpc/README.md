# flat-rpc JavaScript and TypeScript runtime

Install the FlatBuffers peer alongside the runtime. The packed runtime is tested with `flatbuffers@25.2.10` and `flatbuffers@25.9.23`. Only the Node server adapter needs the optional `ws` peer. The `npx flat-rpc` command delegates to the separately installed Rust CLI at `$CARGO_HOME/bin/flat-rpc` or `~/.cargo/bin/flat-rpc`. Set `FLAT_RPC_CLI` to override the executable.

From the repository root, run `npm ci --ignore-scripts` and `npm test`. The browser entry point loads without Node dependencies or a global WebSocket constructor.

```ts
import { encode, decode } from "flat-rpc/wire";

const bytes = encode({ id: 1, kind: "request", route: "notes.Notes.Get", body: payload });
const frame = decode(bytes);
```

Both functions accept an optional second argument setting the maximum total size in bytes (default 1 MiB). Invalid framing or malformed framework errors throw RangeError. The returned body borrows the input when aligned. Keep the input immutable while using it. Dispatch must verify application tables and the connection must enforce direction and call ID sequencing.

## Unary calls

Create one connection per open transport and share its call function across services.

```ts
const connection = createConnection(transport, { timeoutMs: 10000 });
const notes = createNotesClient(connection.call);
const reply = await notes.get({ key: "hello" });
```

The adapter must expose bufferedAmount in bytes, send a complete Uint8Array, and implement close. Forward incoming binary messages to connection.receive and transport loss to connection.disconnected. Use connection.close for intentional shutdown. A new connection gets fresh state. Calls never replay.

The raw call function accepts an optional third argument with signal and timeoutMs. Aborting stops local waiting. RpcError.outcomeUnknown signals that the request may have executed even though no reply arrived. Remote failures carry remoteCode and may include opaque details and retryAfterMs. The connection layer does not retry or interpret application tables.

## Browser WebSocket

Use `const connection = await connectWebSocket(url, options)` from `flat-rpc/websocket` to open one browser WebSocket and pass `connection.call` to a generated service factory. Close it with `connection.close()`. Frame size checks run after browser delivery. Generated clients verify incoming success payloads before unpacking.

Reconnection is off by default. To recover after an established socket drops, keep the same client and observe its state.

```ts
const connection = await connectWebSocket(url, {
  reconnect: { maxAttempts: 5 },
  onStateChange: state => console.log(state),
});
```

The initial handshake must succeed. After a disconnect, the adapter alternates between `backoff` and `connecting` until `open` or the attempt limit. Each delay is randomly chosen from half to all of a ceiling that starts at 250 ms and doubles up to 30 seconds. Opening a socket resets the attempt count. Explicit close, protocol failure and exhausted attempts lead to `closed`.

Calls during recovery reject immediately with `Disconnected`. Pending calls reject with `outcomeUnknown` set to true because a write may already have committed. Check application state before deciding whether to repeat it. The adapter never queues or replays calls.

## JavaScript responder limits

`createServer(options)` from `flat-rpc/server` defaults to 1,024 connections
(`maxConnections`) and 4,096 unsettled operations (`maxActiveCalls`) per
instance. Per connection, `maxHandlers` defaults to 64, `maxFrameBytes` to
1 MiB and `maxBufferedBytes` to 4 MiB. Size limits include frame headers.
Budget for up to 64 MiB of request frames per fully occupied connection
plus outbound bytes, application allocations and host buffers. A host may
retain additional memory outside the runtime's visibility.

Set `timeoutMs` (default 30,000) for handlers. The third argument to
`server.register` accepts `{ methods: { get: { maxHandlers: 8, timeoutMs: 500 } } }`.
Method caps apply across connections and cannot exceed the instance call
limit. Method deadlines can only shorten the server timeout. Limits are
positive integers and timers are capped at 2,147,483,647 ms.

For custom hosts, `server.connect(createState, metadata, transport)` returns
a callable session. Await `session.ready` before delivering complete frames.
Call `session(bytes)` in receive order without awaiting prior responses.
Handle rejection by closing the connection. With a transport, the runtime
serializes sends in completion order and awaits write completion. Include
additional host backlog in `transport.bufferedAmount`. Without a transport
the host takes responsibility for sending the returned bytes and bounding
its queue. Call `await session.close()` on disconnect. The in-memory adapter
from `flat-rpc/testing` also exposes `ready` for asynchronous initialization.

`onConnect(metadata, signal)` gates admission. `onDisconnect(metadata, signal)`
runs once after successful initialization when the session closes. Both
hooks have a 5,000 ms budget (`hookTimeoutMs`). Connection capacity covers
initialization and cleanup. `await server.shutdown()` closes immediately.
Pass a grace period in milliseconds to drain admitted work and writes first.
Cleanup hooks have their own budget after closure.

`context.deadline` uses epoch milliseconds. Respect `context.signal` on
timeout and disconnect. Timers cannot interrupt synchronous code. A promise
that ignores cancellation holds its slot until settlement. Inspect
`server.stats()` for active calls, connections, queued bytes and cumulative
outcomes. `onCallEvent({ id, route, phase })` observes completed, failed,
timedOut and rejected calls plus lateSettlement after cancellation. Outcomes
describe dispatch before transport delivery. Observer failures are isolated.

Observer delivery is best effort. `maxPendingEvents` bounds queued and
unsettled observer callbacks together (default 1,024 per instance).
Excess notifications increment `stats().droppedEvents`. A successful
handler whose reply exceeds the available write budget counts as failed.

## Deno WebSocket hosting

Run this example with `deno run --allow-net=127.0.0.1 example.mjs` in a
project with the package installed. Register your services before serving.

```js
import { createServer } from "flat-rpc/server";
import { createUpgradeHandler } from "flat-rpc/deno";

const rpc = createServer();
const upgrade = createUpgradeHandler(rpc, {
  origins: ["https://example.org"],
  allowMissingOrigin: true,
});
Deno.serve({ hostname: "127.0.0.1", port: 8080 }, request =>
  new URL(request.url).pathname === "/rpc" ? upgrade(request) : new Response("OK")
);
```

Return the upgrade response directly. The host owns TLS and authorization.
Origin matching is exact. Decide separately whether to accept missing Origin.
For identity, supply `authenticate(request)` and return handler state or
`null` to deny access. Browsers cannot set arbitrary WebSocket headers.
Throws and timeouts (5 seconds by default) reject the handshake. Unsettled
checks count toward the handler's limit of 1024 pending authentications.

Set `idleTimeout` in seconds to configure Deno’s idle ping timeout. The default
is 30 seconds. Set it to zero to disable the timeout.

Deno controls compression and assembles messages before the responder checks
the decoded frame limit (1 MiB by default). Text closes the socket with code
4003. While an asynchronous connection hook runs, one binary frame up to
1 MiB can wait. A second early frame closes the connection. Reply admission includes WebSocket `bufferedAmount` alongside queued
framework bytes. OS buffers and peer consumption are invisible. Run
`npm run test:deno` from the package directory for native loopback tests.

## Node.js WebSocket hosting

Install the optional peer with `npm install ws@^8.23.3`. Run this ESM example with
`RPC_TOKEN` set and register your generated services on `rpc` before listening.

```js
import { createServer } from "flat-rpc/server";
import { createNodeServer, createUpgradeHandler } from "flat-rpc/node";
import { createServer as http } from "node:http";

const rpc = createServer();
const policy = {
  origins: ["https://example.org"],
  allowMissingOrigin: true,
  heartbeatMs: 30000,
  maxPendingAuthentications: 128,
  authenticationTimeoutMs: 5000,
  authenticate(request) {
    const token = process.env.RPC_TOKEN;
    return token && request.headers.authorization === "Bearer " + token
      ? { user: "demo" } : null;
  },
};
const standalone = createNodeServer(rpc, policy);
standalone.listen(8080, "127.0.0.1");

const existing = http((_, response) => response.end("OK"));
existing.on("upgrade", createUpgradeHandler(rpc, policy));
existing.listen(8081, "127.0.0.1");

process.once("SIGINT", async () => {
  standalone.close();
  existing.close();
  await rpc.shutdown(1000);
});
```

Choose one listener or use both as above. Use an existing HTTPS server for TLS.
The host owns authorization. Origins match exactly and missing Origin has a
separate policy. Browser WebSockets cannot set arbitrary headers such as
Authorization, so use a browser-compatible session mechanism and validate Origin.
Authentication is optional. Its result becomes `context.state`. Returning null,
throwing or exceeding the deadline rejects the upgrade. Pending checks default
to 1024 per upgrade handler and stay charged until settlement.

Native ping/pong is off by default. When enabled, a missing pong by the next
interval closes that connection. Incoming messages are capped at 1 MiB and
the responder accounts for writes until ws reports completion.
Write completion does not expose OS buffers or confirm peer consumption.
Compression is disabled by default. Set `perMessageDeflate: true` to negotiate
it explicitly. The 1 MiB limit still applies after decompression.

## Bun hosting

Pass the registered responder to `createBunAdapter` from `flat-rpc/bun`.
Use the returned callbacks directly or route WebSocket requests to
`adapter.fetch(request, server)` in an existing host with `adapter.websocket`.

```ts
const adapter = createBunAdapter(responder, {
  origins: ["https://app.example.org"],
  allowMissingOrigin: false,
  authenticate: request => verifySession(request.headers.get("Cookie")),
})
const host = Bun.serve({ port: 8080, ...adapter })
```

Origins match exactly. Set an explicit policy for clients without Origin.
Authenticate separately and return connection state or null to deny access.
Browsers control handshake headers. The adapter limits pending checks to
1024 and denies after five seconds by default. Unsettled checks retain
capacity. Bun handles native pings unless you set `sendPings: false`.

Compression defaults to off. Set `perMessageDeflate: true` to negotiate
compression with Bun. The adapter checks decoded messages against
`maxPayloadLength` (1 MiB by default) before holding at most one frame
during connection setup. A second frame during setup closes the socket.
The responder also enforces `maxFrameBytes`. Raise both for larger requests.

The responder counts queued replies and the write awaiting Bun's drain
callback. The adapter reports additional bytes visible to
`getBufferedAmount()` where available. Host and kernel buffers outside
that measurement can exceed the responder's byte budget.

Run the Notes and callback tests from the repository root after installing
workspace dependencies with `npm ci`.

```sh
cargo build --bin flat-rpc
target/debug/flat-rpc flatc
npm run build -w flat-rpc
bun test tests/bun.test.mjs
```

## Cloudflare Workers and active Durable Objects

Use the same upgrade handler in a module Worker or as an active Durable
Object's `fetch` method. Create one responder and handler per isolate or
object instance so capacity limits span upgrades within that instance.

```js
import { createUpgradeHandler } from "flat-rpc/workers";
import { createServer } from "flat-rpc/server";

const rpc = createServer(); // Register generated services here.

export default {
  fetch: createUpgradeHandler(rpc, {
    origins: ["https://app.example.org"],
    allowMissingOrigin: false,
    // Supply authenticate(request) to return session state or null.
  }),
};
```

The adapter checks Origin before authentication and accepts a WebSocketPair
only after both checks pass. Origin alone cannot authenticate a caller.
It retains at most one binary message up to 1 MiB while `onConnect` runs.
Overflow or text closes the connection. The responder enforces the decoded
frame limit and bounds queued replies with `maxBufferedBytes`. Workers
controls compression and exposes no reliable write completion or drain
signal. Once `send` returns, host buffers are opaque and can exceed this
budget. Durable Object hibernation and state restoration are unsupported.

From this package directory run `npm ci --prefix test/workers --workspaces=false`
and `npm run test:workers`. The isolated Miniflare fixture pins workerd in
its lockfile and uses compatibility date `2026-07-30`.
