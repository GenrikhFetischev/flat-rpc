import assert from "node:assert/strict";
import { build } from "esbuild";
import { Miniflare, convertV4MiniflareOptions } from "miniflare";
import { encode, decode } from "../../dist/wire.js";

const { outputFiles } = await build({
  entryPoints: ["test/workers/worker.js"], bundle: true, format: "esm", write: false,
});
const timeout = setTimeout(() => assert.fail("Workers test timed out"), 15000);
const runtime = new Miniflare(convertV4MiniflareOptions({
  modules: true, script: outputFiles[0].text, compatibilityDate: "2026-07-30",
  durableObjects: { ROOM: "Room" },
}));
const headers = { upgrade: "websocket", origin: "https://example.org", authorization: "test" };
const event = (socket, name) => new Promise(resolve => socket.addEventListener(name, resolve, { once: true }));
const frame = id => encode({ kind: "request", route: "S.a", id, body: new Uint8Array() });
try {
  for (const path of ["/", "/room"]) {
    const open = headers => runtime.dispatchFetch("http://localhost" + path, { headers });
    assert.equal((await open({ upgrade: "websocket" })).status, 403);
    assert.equal((await open({ ...headers, origin: "https://evil.org" })).status, 403);
    assert.equal((await open({ upgrade: "websocket", origin: headers.origin })).status, 401);
    const { webSocket: socket } = await open(headers);
    socket.accept();
    socket.send(frame(1));
    assert.equal(decode(new Uint8Array((await event(socket, "message")).data)).body[0], 42);
    socket.close();
  }
  const { webSocket: limited } = await runtime.dispatchFetch("http://localhost/limited", { headers });
  limited.accept();
  limited.send(frame(1));
  assert.equal(decode(new Uint8Array((await event(limited, "message")).data)).kind, "error");
  limited.close();

  const slow = async path => {
    const { webSocket } = await runtime.dispatchFetch("http://localhost" + path, { headers });
    webSocket.accept();
    webSocket.send(frame(1));
    return webSocket;
  };
  const first = await slow("/slow");
  assert.equal((await Promise.race([event(first, "message"), event(first, "close")])).type, "message");
  first.close();
  const overflow = await slow("/blocked");
  overflow.send(frame(2));
  assert.equal((await Promise.race([event(overflow, "message"), event(overflow, "close")])).type, "close");
} finally {
  await runtime.dispose();
  clearTimeout(timeout);
}
