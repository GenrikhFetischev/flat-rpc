import { createServer } from "node:http";
import { test } from "node:test";
import assert from "node:assert/strict";
import { spawn } from "node:child_process";
import { once } from "node:events";
import { createInterface } from "node:readline";
import { build } from "esbuild";
import { chromium } from "playwright";

test("two browser clients exercise Notes CRUD, authorization and recovery", { timeout: 30000 }, async t => {
  const bundle = await build({
    stdin: {
      contents: `
        export { connectWebSocket } from "flat-rpc/websocket";
        export { createClient, createNotesClient } from "./generated/rpc.ts";
        export { createNotebookClient } from "./generated/crud/rpc.ts";
        export { RpcError } from "flat-rpc";
      `,
      resolveDir: process.cwd(),
    },
    bundle: true, globalName: "rpc", platform: "browser", write: false,
  });
  const host = createServer((_, res) => {
    res.writeHead(200, { "Content-Type": "text/html" });
    res.end("<title>Notes</title>");
  });
  host.listen(0, "127.0.0.1");
  await once(host, "listening");
  t.after(() => host.close());
  const origin = "http://127.0.0.1:" + host.address().port;
  const server = spawn("./target/debug/examples/websocket", [origin], { stdio: ["ignore", "pipe", "inherit"] });
  const lines = createInterface({ input: server.stdout });
  t.after(() => {
    lines.close();
    server.kill();
  });
  const [addr] = await Promise.race([
    once(lines, "line"),
    once(server, "exit").then(() => { throw new Error("listener exited before startup"); }),
  ]);
  assert.match(addr, /^127\.0\.0\.1:\d+$/);
  const browser = await chromium.launch({ channel: process.env.BROWSER_CHANNEL });
  t.after(() => browser.close());
  const traces = [];
  t.after(() => { if (!t.passed) console.error(JSON.stringify(traces)); });
  const pages = await Promise.all([0, 1].map(async index => {
    const page = await browser.newPage();
    const sockets = traces[index] = [];
    page.on("websocket", socket => {
      const trace = { sent: [], received: [] };
      sockets.push(trace);
      socket.on("framesent", ({payload}) => {
        if (!Buffer.isBuffer(payload) || payload.length < 8) return;
        trace.sent.push([payload.readUInt32LE(4), payload.toString("ascii", 8, 8 + payload.readUInt16LE(2))]);
      });
      socket.on("framereceived", ({payload}) => trace.received.push(payload.readUInt32LE(4)));
    });
    await page.context().addCookies([{
      url: origin, name: "demo", value: index === 0 ? "writer" : "reader", httpOnly: true,
    }]);
    await page.goto(origin);
    await page.addScriptTag({ content: bundle.outputFiles[0].text });
    return page;
  }));

  await Promise.all(pages.map(async (page, index) => {
    const result = await page.evaluate(async addr => {
      const connection = await rpc.connectWebSocket("ws://" + addr);
      const notes = rpc.createNotesClient(connection.call);
      const key = { key: "hello" };
      const [note, status] = await Promise.all([notes.get(key), notes.exists(key)]);
      const error = await notes.get({key: "absent"}).catch(e =>
        e instanceof rpc.RpcError && [e.code, e.remoteCode]);
      const again = await notes.get(key);
      window.session = { connection, notes };
      return [note.text, status.exists, error, again.text];
    }, addr);
    assert.deepEqual(result, ["Hello from Rust", true, ["Application", 1000], "Hello from Rust"]);
    assert.deepEqual(traces[index], [{
      sent: [[1, "notes.Notes.Get"], [2, "notes.Notes.Exists"], [3, "notes.Notes.Get"], [4, "notes.Notes.Get"]],
      received: [2, 1, 3, 4],
    }]);
  }));

  // The first browser sends malformed and oversized messages on new sockets.
  // The second browser must still be able to use its original connection.
  for (const size of [3, 1048577]) {
    const closed = await pages[0].evaluate(({ addr, size }) => new Promise(resolve => {
      const socket = new WebSocket("ws://" + addr);
      let sent = false;
      socket.onopen = () => {
        const bytes = new Uint8Array(size);
        if (size > 8) {
          // A valid request prefix with a bad body would get InvalidRequest
          // if the server let this over-limit message through.
          bytes.set([1, 1, 18, 0, 1, 0, 0, 0]);
          bytes.set(new TextEncoder().encode("notes.Notes.Exists"), 8);
        }
        socket.send(bytes);
        sent = true;
      };
      socket.onclose = () => resolve(sent);
      socket.onmessage = () => resolve(false);
    }), {addr, size});
    assert.equal(closed, true);
    assert.equal(await pages[1].evaluate(async () =>
      (await session.notes.get({key: "hello"})).text), "Hello from Rust");
  }
  assert.equal(traces[1].length, 1);

  const aborted = await pages[1].evaluate(async addr => {
    const connection = await rpc.connectWebSocket("ws://" + addr);
    const controller = new AbortController();
    const cancellable = rpc.createNotesClient((route, body) =>
      connection.call(route, body, { signal: controller.signal }));
    const notes = rpc.createNotesClient(connection.call);
    const key = {key: "hello"};
    const first = cancellable.get(key).catch(e => e.code);
    controller.abort();
    await notes.exists(key);
    const again = await notes.get(key);
    connection.close();
    return [await first, again.text];
  }, addr);
  assert.deepEqual(aborted, ["Aborted", "Hello from Rust"]);
  assert.deepEqual(traces[1][1].received, [2, 1, 3]);

  const disconnected = await pages[1].evaluate(async () => {
    const calls = [session.notes.get({key: "hello"}), session.notes.exists({key: "hello"})];
    session.connection.close();
    return Promise.all(calls.map(call => call.catch(e => [e.code, e.outcomeUnknown])));
  });
  assert.deepEqual(disconnected, [["Disconnected", true], ["Disconnected", true]]);
  assert.equal(traces[1].length, 2);
  assert.deepEqual(traces[1][0].sent.map(([id]) => id), [1, 2, 3, 4, 5, 6, 7, 8]);

  const start = traces[0].length;
  const recovery = await pages[0].evaluate(async addr => {
    const reopened = Promise.withResolvers();
    let opens = 0;
    const client = await rpc.connectWebSocket("ws://" + addr, {
      reconnect: { maxAttempts: 2 },
      onStateChange(state) {
        if (state === "open" && ++opens === 2) reopened.resolve();
      },
    });
    const book = rpc.createNotebookClient(client.call);
    const key = { key: "draft" };
    const failure = e => [e.code, e.outcomeUnknown];
    const lost = await book.create({ ...key, text: "first" }).catch(failure);
    if (lost[0] !== "Disconnected") throw new Error("expected lost Create reply");
    const offline = await book.get(key).catch(failure);
    await reopened.promise;
    const saved = await book.get(key);
    client.close();
    return [lost, offline, saved.text];
  }, addr + "/drop-create-reply");
  assert.deepEqual(recovery, [["Disconnected", true], ["Disconnected", false], "first"]);
  assert.deepEqual(traces[0].slice(start), [
    { sent: [[1, "notebook.Notebook.Create"]], received: [] },
    { sent: [[1, "notebook.Notebook.Get"]], received: [1] },
  ]);

  const access = await pages[1].evaluate(async addr => {
    const client = await rpc.connectWebSocket("ws://" + addr);
    const book = rpc.createNotebookClient(client.call);
    const note = { key: "draft", text: "forbidden" };
    const denied = e => e.remoteCode;
    // A malformed body would fail verification if it reached dispatch.
    const blocked = await client.call("notebook.Notebook.Create", new Uint8Array()).catch(denied);
    const results = [blocked, await book.create(note).catch(denied), await book.update(note).catch(denied),
      await book.delete({key: note.key}).catch(denied), (await book.get({key: note.key})).text];
    client.close();
    return results;
  }, addr);
  assert.deepEqual(access, [1003, 1003, 1003, 1003, "first"]);

  const edits = await pages[0].evaluate(async () => {
    const book = rpc.createNotebookClient(session.connection.call);
    const key = { key: "draft" };
    const note = { ...key, text: "second" };
    const code = e => e.remoteCode;
    const fresh = await book.create({key: "new", text: "created"});
    const duplicate = await book.create(note).catch(code);
    const updated = await book.update(note);
    const controller = new AbortController();
    const read = book.get(key, {signal: controller.signal}).catch(e => e.code);
    controller.abort();
    return [fresh.text, duplicate, updated.text, await read, (await book.get(key)).text,
      (await book.delete(key)).text, await book.get(key).catch(code), await book.update(note).catch(code)];
  });
  assert.deepEqual(edits, ["created", 1001, "second", "Aborted", "second", "second", 1000, 1000]);

  await pages[1].context().clearCookies();
  assert.equal(await pages[1].evaluate(async addr =>
    rpc.connectWebSocket("ws://" + addr).then(c => { c.close(); return "accepted"; }, e => e.code),
    addr), "Disconnected");
  await pages[1].context().addCookies([{url: origin, name: "demo", value: "reader", httpOnly: true}]);

  for (const useSafe of [false, true]) {
    const start = traces[1].length;
    const result = await pages[1].evaluate(async ({ addr, useSafe }) => {
      const connection = await rpc.connectWebSocket("ws://" + addr);
      const routes = [];
      const client = rpc.createClient(connection.call, [next => (route, bytes, options) => {
        routes.push(route);
        return next(route, bytes, options);
      }]);
      const notes = useSafe ? client.safe.notes : client.notes;
      async function run(promise) {
        const outcome = useSafe ? await promise : await promise.then(
          value => ({ ok: true, value }), error => ({ ok: false, error }));
        if (outcome.ok) return outcome.value;
        if (!(outcome.error instanceof rpc.RpcError)) throw outcome.error;
        return outcome.error.code;
      }
      const key = {key: "hello"};
      // The server holds the first Get until Exists, guaranteeing a timeout.
      const timeout = await run(notes.get(key, {timeoutMs: 20}));
      const exists = await run(notes.exists(key));
      const missing = await run(notes.get({key: "absent"}));
      const pending = run(notes.get(key));
      connection.close();
      return [timeout, exists, missing, await pending, routes];
    }, { addr, useSafe });
    const routes = ["notes.Notes.Get", "notes.Notes.Exists", "notes.Notes.Get", "notes.Notes.Get"];
    assert.deepEqual(result, ["Timeout", {exists: true}, "Application", "Disconnected", routes]);
    assert.deepEqual(traces[1].slice(start).map(socket => socket.sent),
      [routes.map((route, i) => [i + 1, route])]);
  }
});
