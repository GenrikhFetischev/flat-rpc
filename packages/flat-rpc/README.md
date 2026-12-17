# flat-rpc TypeScript client

Generated bindings also require `flatbuffers@25.9.23`. The `npx flat-rpc` command delegates to the separately installed Rust CLI at `$CARGO_HOME/bin/flat-rpc` or `~/.cargo/bin/flat-rpc`. Set `FLAT_RPC_CLI` to override the executable.

From the repository root, run `npm ci --ignore-scripts` and `npm test`. The workspace builds a browser-compatible module without runtime dependencies.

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
