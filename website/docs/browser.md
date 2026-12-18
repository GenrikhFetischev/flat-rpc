---
title: Run two browser sessions
---

<p class="intro">Move from a single local process to a shared Rust listener. Follow a writer and a reader through the same notebook.</p>

## Run the browser test

<p>In a separate directory, clone the beta. Use stable Rust, Node 26.15.1 with npm and curl. The script installs dependencies and headless Chromium, runs the checks and shuts down both listeners.</p>

~~~ Terminal
git clone --branch v0.1.0-beta.1 --depth 1 https://github.com/GenrikhFetischev/flat-rpc.git
cd flat-rpc
sh examples/notes/check.sh --browser
~~~

<p>Look for <code>two browser clients exercise Notes CRUD, authorization and recovery</code> and zero failures. To use installed Chrome, prefix the last command with <code>BROWSER_CHANNEL=chrome</code>.</p>

## Follow a write

<p>Compare <a href="https://github.com/GenrikhFetischev/flat-rpc/blob/v0.1.0-beta.1/examples/notes/crud.fbs">Notebook</a> with Notes. Create and Update require both key and text. Inside a browser module with a WebSocket URL and a writer session, the sequence looks like this.</p>

~~~ TypeScript · writer example
import { connectWebSocket } from "flat-rpc/websocket";
import { createNotebookClient } from "./generated/crud/rpc.js";

async function edit(url: string) {
  const connection = await connectWebSocket(url);
  try {
    const book = createNotebookClient(connection.call);
    const key = { key: "today" };
    await book.create({ ...key, text: "first" });
    const saved = await book.get(key, { timeoutMs: 2000 });
    await book.update({ ...key, text: saved.text + " draft" });
    await book.delete(key);
  } finally {
    connection.close();
  }
}
~~~

<p>Trace the route through the <a href="https://github.com/GenrikhFetischev/flat-rpc/blob/v0.1.0-beta.1/examples/notes/examples/websocket.rs">listener</a> into the <a href="https://github.com/GenrikhFetischev/flat-rpc/blob/v0.1.0-beta.1/examples/notes/examples/websocket/notebook.rs">handler</a>. A reader can fetch the saved value while it exists. The server rejects a reader’s write before the handler runs.</p>

## When a reply goes missing

<p>The <a href="https://github.com/GenrikhFetischev/flat-rpc/blob/v0.1.0-beta.1/examples/notes/browser.mjs">browser test</a> drops a connection after Create commits. A disconnect with <code>outcomeUnknown</code> means the write may already have succeeded. Reconnect, read the key and compare the stored value. Reconnect is opt-in and never replays requests.</p>
<p>Aborting via <code>{ signal: controller.signal }</code> stops local waiting. It cannot undo a write. Replace the demo’s forgeable cookies and in-memory store with authenticated sessions, access checks, TLS and durable storage before deployment.</p>
