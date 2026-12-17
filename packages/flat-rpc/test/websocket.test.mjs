import { test } from "node:test";
import assert from "node:assert/strict";
import { connectWebSocket } from "../dist/websocket.js";
import { encode, decode } from "../dist/wire.js";

const body = Uint8Array.of(42);
function setup(t, maxAttempts) {
  t.mock.timers.enable({ apis: ["setTimeout"] });
  t.mock.method(Math, "random", () => 0.5);
  const sockets = [], events = [];
  const original = globalThis.WebSocket;
  t.after(() => { globalThis.WebSocket = original; });
  globalThis.WebSocket = class {
    static OPEN = 1;
    bufferedAmount = 0;
    sent = [];
    constructor() { sockets.push(this); }
    open() { this.readyState = 1; this.onopen(); }
    send(bytes) { this.sent.push(decode(bytes).id); }
    close() { this.readyState = 3; }
    reply(value) {
      this.onmessage({data: encode({kind:"success", id:1, body:Uint8Array.of(value)}).buffer});
    }
  };
  const connecting = connectWebSocket("ws://localhost", {
    reconnect: maxAttempts === undefined ? undefined : { maxAttempts },
    onStateChange: state => events.push(state),
  });
  return { connecting, sockets, events, tick: ms => t.mock.timers.tick(ms) };
}

test("fresh IDs isolate stale callbacks and disconnected calls never queue", async t => {
  const { connecting, sockets, events, tick } = setup(t, 2);
  const [first] = sockets;
  first.open();
  const { call, close } = await connecting;
  const lost = call("Counter.Write", body);
  first.onerror();
  first.onclose();
  await assert.rejects(lost, {code:"Disconnected", outcomeUnknown:true});
  await assert.rejects(call("Counter.Read", body), {code:"Disconnected", outcomeUnknown:false});
  tick(187);
  assert.equal(sockets.length, 1);
  tick(1);
  const next = sockets[1];
  await assert.rejects(call("Counter.Read", body), {code:"Disconnected"});
  next.open();
  assert.deepEqual(next.sent, []);
  const fresh = call("Counter.Read", body);
  first.reply(7);
  first.onclose();
  next.reply(8);
  assert.deepEqual(await fresh, Uint8Array.of(8));
  assert.deepEqual(first.sent, [1]);
  assert.deepEqual(next.sent, [1]);
  close();
  assert.deepEqual(events, ["connecting","open","backoff","connecting","open","closed"]);
});

test("backoff doubles and stops at the configured attempt limit", async t => {
  const { connecting, sockets, events, tick } = setup(t, 2);
  sockets[0].open();
  await connecting;
  sockets[0].onclose();
  tick(188);
  sockets[1].onerror();
  tick(374);
  assert.equal(sockets.length, 2);
  tick(1);
  sockets[2].onclose();
  tick(60000);
  assert.equal(sockets.length, 3);
  assert.equal(events.at(-1), "closed");
});

for (const mode of ["disabled","backoff","connecting"]) {
  test("no further sockets when " + mode, async t => {
    const { connecting, sockets, events, tick } = setup(t, mode === "disabled" ? undefined : 3);
    sockets[0].open();
    const client = await connecting;
    sockets[0].onclose();
    if (mode === "connecting") tick(188);
    if (mode !== "disabled") client.close();
    tick(60000);
    assert.equal(sockets.length, mode === "connecting" ? 2 : 1);
    assert.equal(sockets.at(-1).readyState, 3);
    assert.equal(events.at(-1), "closed");
  });
}

test("failed initial handshake rejects without starting background retries", async t => {
  const { connecting, sockets, events, tick } = setup(t, 2);
  sockets[0].onerror();
  await assert.rejects(connecting, { code: "Disconnected" });
  tick(60000);
  assert.equal(sockets.length, 1);
  assert.deepEqual(events, ["connecting", "closed"]);
});

test("protocol failures remain terminal with reconnect enabled", async t => {
  const { connecting, sockets, tick } = setup(t, 2);
  sockets[0].open();
  const client = await connecting;
  const call = client.call("Counter.Read", body);
  sockets[0].onmessage({ data: new ArrayBuffer(0) });
  await assert.rejects(call, { code: "Protocol" });
  sockets[0].onclose();
  tick(60000);
  assert.equal(sockets.length, 1);
});
