---
title: Call server methods from your client
---

<p class="intro">flat-rpc is a framework for type-safe remote procedure calls (RPC). Define a service once in a FlatBuffers schema, and flat-rpc generates a client you can call and a server interface you implement.</p>

Imagine you’re building a notes app. The client needs to fetch a note by key, and the server knows how to find it. With flat-rpc, both sides get their request and reply types from the same definition.

<div class="flow" aria-label="A client requests a note by key and the server returns its text">
  <div><strong>Client</strong><code>await notes.get({ key: "hello" })</code></div>
  <span aria-hidden="true">→</span>
  <div><strong>Server</strong><code>Look up "hello"</code></div>
  <span aria-hidden="true">→</span>
  <div><strong>Reply · note.text</strong><samp>"Buy coffee"</samp></div>
</div>

You write the lookup. flat-rpc encodes the request as binary data, routes it to the right handler and matches the reply to the waiting call.

## When is flat-rpc a good fit?

It works well when you control both sides of an application and make frequent calls that each need one reply.

- **Interactive web apps** can load, search and save records concurrently over one WebSocket.
- **Desktop apps** can call a local engine in another process through the same typed interface.
- **Internal services** can share a schema and catch mismatched types when they regenerate and compile their code.

If clients need a continuous stream of updates, plan a separate channel for those events. flat-rpc currently supports one request and one reply per call.

## Supported languages

The **0.2 alpha** supports **Rust and TypeScript** on either side. You can run a Rust client against a TypeScript server or use the same language for both. The [Next tutorials](./next.md) use the development checkout to show all four combinations.

The **0.1 beta** tutorial below uses a TypeScript client and a Rust server.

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


Your application owns persistence, authentication and TLS. See [browser integration](./browser.md) and [schema support](./reference.md) for details.
