---
title: Call Rust from TypeScript
---

<p class="intro">flat-rpc turns a FlatBuffers schema into a typed TypeScript client and a Rust service interface. You write the Rust handler and call it from TypeScript with <code>await</code>.</p>

<div class="flow" aria-label="Reading a note from a Rust service">
  <div><strong>TypeScript caller</strong><code>await notes.get({ key: "hello" })</code></div>
  <span aria-hidden="true">→</span>
  <div><strong>Rust handler</strong><code>Store::get</code></div>
  <span aria-hidden="true">→</span>
  <div><strong>Reply · note.text</strong><samp>"Hello from Rust"</samp></div>
</div>

Here, the Rust handler looks up a note and returns it. The TypeScript caller reads its text from `note.text`. flat-rpc handles binary encoding, routes the request and matches the reply to the waiting call, even when several calls share one WebSocket.

<div class="actions">
  <a class="cta" href="tutorial.html">Build the Notes example →</a>
  <a href="playground.html">Try the Next playground</a>
</div>

## Define the service once

Both methods below accept a note key. The schema tells the client that <code>get</code> returns a note and <code>exists</code> returns a status.

~~~ schema.fbs
namespace notes;

table NoteKey { key:string; }
table Note { key:string; text:string; }
table NoteStatus { exists:bool; }

rpc_service Notes {
  Get(NoteKey):Note;
  Exists(NoteKey):NoteStatus;
}
~~~

## Call the generated methods

The generated client sends a method name alongside the binary payload. For <code>notes.get</code>, that route is <code>notes.Notes.Get</code>. The Rust router uses it to distinguish two methods that accept the same input.

~~~ TypeScript · inside an async function
const notes = createNotesClient(connection.call);
const key = { key: "hello" };
if ((await notes.exists(key)).exists) {
  console.log((await notes.get(key)).text);
}
~~~


## Where it fits

<p>Use this experimental beta for unary calls with one request and one reply. Start with a local process or use the included WebSocket transport for concurrent browser calls. Streaming is unsupported. Your application owns persistence, authentication and TLS.</p>
<p>Already running a service? Jump to <a href="browser.html">browser integration</a> or check <a href="reference.html">schema support</a>.</p>
