---
title: One schema. Two languages.
---

<p class="intro">Call async Rust handlers from TypeScript. Define each operation once in FlatBuffers and generate both sides of the call.</p>
<a class="cta" href="tutorial.html">Make your first call →</a>
<div class="flow" aria-label="A Get call from TypeScript to Rust">
<div>TypeScript<b>notes.get</b></div><span>NoteKey →<br>← Note</span><div>Rust<b>Store::get</b></div>
</div>

## How does the responder choose a handler?

<p>These methods accept the same input. One returns a note. The other answers a yes-or-no question.</p>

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

<p>The generated client sends a fully qualified route alongside the binary payload. For <code>notes.get</code>, that route is <code>notes.Notes.Get</code>. The Rust router selects the handler by name before decoding the request.</p>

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
