import { readFileSync, mkdirSync, writeFileSync, copyFileSync } from "node:fs";
import { fileURLToPath } from "node:url";
process.chdir(fileURLToPath(new URL(".", import.meta.url)));
const out = "../target/pages/";
mkdirSync(out, { recursive: true });
const read = path => readFileSync(path, "utf8").trimEnd();
const repo = "https://github.com/GenrikhFetischev/flat-rpc";
const notes = repo + "/tree/v0.1.0-beta.1/examples/notes";
const source = path => read("../examples/notes/" + path);
const code = (name, value) => `<figure><figcaption>${name}<button type="button">Copy</button></figcaption><pre><code>${value.replaceAll("&","&amp;").replaceAll("<","&lt;")}</code></pre></figure>`;
const shell = value => code("Terminal", value);
const pages = [
["index", "Overview", "One schema. Two languages.", `
<p class="intro">Call async Rust handlers from TypeScript. Define each operation once in FlatBuffers and generate both sides of the call.</p>
<a class="cta" href="tutorial.html">Make your first call →</a>
<div class="flow" aria-label="A Get call from TypeScript to Rust">
<div>TypeScript<b>notes.get</b></div><span>NoteKey →<br>← Note</span><div>Rust<b>Store::get</b></div>
</div>
<h2>How does the server know what to run?</h2>
<p>These methods accept the same input. One returns a note. The other answers a yes-or-no question.</p>
${code("schema.fbs",source("schema.fbs"))}
<p>The generated client sends a fully qualified route alongside the binary payload. For <code>notes.get</code>, that route is <code>notes.Notes.Get</code>. The Rust router selects the handler by name before decoding the request.</p>
${code("TypeScript · inside an async function", `const notes = createNotesClient(connection.call);
const key = { key: "hello" };
if ((await notes.exists(key)).exists) {
  console.log((await notes.get(key)).text);
}`)}
<h2>Where it fits</h2>
<p>Use this experimental beta for unary calls with one request and one reply. Start with a local process or use the included WebSocket transport for concurrent browser calls. Streaming is unsupported. Your application owns persistence, authentication and TLS.</p>
<p>Already running a service? Jump to <a href="browser.html">browser integration</a> or check <a href="reference.html">schema support</a>.</p>`],
["tutorial", "Your first call", "Read a note from Rust", `
<p class="intro">Build a TypeScript client and a Rust executable in an empty directory. You’ll see the route and the decoded reply for every call.</p>
<p>Use a macOS or Linux shell, stable Rust with Cargo, Node.js with npm (the project pins Node 26.15.1), and curl or flatc 26.12.11. Keep Cargo’s bin directory on PATH. The first build needs internet access.</p>
<h2>1. Create the project</h2>
<p>Run these commands in the same terminal. The Cargo package installs the generator. The npm package supplies the client runtime.</p>
${shell(`mkdir hello-notes && cd hello-notes
mkdir src
cargo install flat-rpc-cli --version '=0.1.0-beta.1' --locked
echo '{"private":true,"type":"module"}' > package.json
npm install --ignore-scripts --no-audit --no-fund flat-rpc@0.1.0-beta.1 flatbuffers@25.9.23 typescript@7.0.2`)}
<h2>2. Define the contract</h2>
<p>Save each file under the name above its code block. All paths are relative to <code>hello-notes</code>. The namespace and service name become the first two parts of every route.</p>
${code("schema.fbs",source("schema.fbs"))}
<h2>3. Connect Cargo to the schema</h2>
<p>The dependency alias makes the Rust runtime available as <code>flat_rpc_server</code>, the name used by the generated adapter. Cargo runs the build script before compiling your handler.</p>
${code("Cargo.toml",read("tutorial/Cargo.toml"))}
${code("build.rs",source("build.rs"))}
<h2>4. Implement the service</h2>
<p>The first two modules load Cargo’s generated files. Store recognizes one key, <code>hello</code>. Get returns an application error for any other key. Exists returns a boolean. The entry point reads one request from stdin and writes only binary data to stdout.</p>
${code("src/main.rs",source("src/main.rs"))}
<h2>5. Generate and compile</h2>
<p>The CLI resolves the pinned FlatBuffers compiler on first use. TypeScript emits JavaScript into <code>dist</code>. Cargo builds the executable under <code>target/debug</code>.</p>
${shell(`flat-rpc generate schema.fbs --ts generated
node_modules/.bin/tsc --strict --module nodenext --target es2022 --outDir dist generated/rpc.ts
cargo build`)}
<h2>6. Send three calls</h2>
<p>The generated TypeScript client takes a function that exchanges bytes. This Node script passes the route as an argument and the payload as stdin. It starts a process per request and blocks while it runs, so keep this adapter local.</p>
${code("client.mjs",read("tutorial/client.mjs"))}
${shell("node client.mjs")}
${code("Expected output",`notes.Notes.Get
Hello from Rust
notes.Notes.Exists
true
notes.Notes.Exists
false`)}
<p>Change the last key to <code>hello</code> and run the script again. Only the last result changes. Try Get with a missing key and the process exits with an error. This simple adapter loses the numeric error code. The WebSocket transport preserves it.</p>
<details><summary>Build or execution failed?</summary><p>Run <code>flat-rpc flatc</code> to check compiler resolution. Unset an incompatible FLATC override. If Node cannot find the executable, check <code>cargo build</code> succeeded and that CARGO_TARGET_DIR hasn’t redirected the output. If a method is missing after editing the schema, repeat step 5.</p></details>`],
["extend","Add a method","Add a preview operation",`
<p class="intro">Extend the project from the first tutorial. Return just the first word of the note without changing the existing Get behavior.</p>
<h2>Reuse the same tables</h2>
<p>Insert this declaration below Exists inside <code>rpc_service Notes</code> in schema.fbs.</p>
${code("schema.fbs · addition","  Preview(NoteKey):Note;")}
<p>Regenerate the client and run Cargo’s type checker. Expect a missing <code>preview</code> implementation on Store. That compiler error tells you exactly which handwritten code needs to change.</p>
${shell(`flat-rpc generate schema.fbs --ts generated
cargo check`)}
<h2>Implement the new trait method</h2>
<p>Place this inside <code>impl Notes for Store</code>. Calling Get shares its missing-key behavior. The question mark propagates that error before we touch the text.</p>
${code("src/main.rs · addition",`    async fn preview(
        &self,
        ctx: &flat_rpc_server::CallContext,
        request: NoteKeyT,
    ) -> Result<NoteT, RpcError> {
        let mut note = self.get(ctx, request).await?;
        note.text = note.text.as_deref()
            .and_then(|s| s.split_whitespace().next())
            .map(str::to_owned);
        Ok(note)
    }`)}
<h2>Check both results</h2>
${code("client.mjs · append",`console.log((await notes.preview(key)).text);
console.log((await notes.get(key)).text);`)}
${shell(`cargo build
node_modules/.bin/tsc --strict --module nodenext --target es2022 --outDir dist generated/rpc.ts
node client.mjs`)}
${code("Last four lines",`notes.Notes.Preview
Hello
notes.Notes.Get
Hello from Rust`)}
<p>Preview and Get share the same request and response types. Their routes are different. In an authenticated service, include the new route in your access policy and test both allowed and denied calls.</p>`],
["browser","Browser & WebSocket","Run two browser sessions",`
<p class="intro">Move from a single local process to a shared Rust listener. Follow a writer and a reader through the same notebook.</p>
<h2>Run the browser test</h2>
<p>In a separate directory, clone the beta. Use stable Rust, Node 26.15.1 with npm and curl. The script installs dependencies and headless Chromium, runs the checks and shuts down both listeners.</p>
${shell(`git clone --branch v0.1.0-beta.1 --depth 1 ${repo}.git
cd flat-rpc
sh examples/notes/check.sh --browser`)}
<p>Look for <code>two browser clients exercise Notes CRUD, authorization and recovery</code> and zero failures. To use installed Chrome, prefix the last command with <code>BROWSER_CHANNEL=chrome</code>.</p>
<h2>Follow a write</h2>
<p>Compare <a href="${notes}/crud.fbs">Notebook</a> with Notes. Create and Update require both key and text. Inside a browser module with a WebSocket URL and a writer session, the sequence looks like this.</p>
${code("TypeScript · writer example",`import { connectWebSocket } from "flat-rpc/websocket";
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
}`)}
<p>Trace the route through the <a href="${notes}/examples/websocket.rs">listener</a> into the <a href="${notes}/examples/websocket/notebook.rs">handler</a>. A reader can fetch the saved value while it exists. The server rejects a reader’s write before the handler runs.</p>
<h2>When a reply goes missing</h2>
<p>The <a href="${notes}/browser.mjs">browser test</a> drops a connection after Create commits. A disconnect with <code>outcomeUnknown</code> means the write may already have succeeded. Reconnect, read the key and compare the stored value. Reconnect is opt-in and never replays requests.</p>
<p>Aborting via <code>{ signal: controller.signal }</code> stops local waiting. It cannot undo a write. Replace the demo’s forgeable cookies and in-memory store with authenticated sessions, access checks, TLS and durable storage before deployment.</p>`],
["reference","Reference","Types and failure modes",`
<p class="intro">Check how a schema maps to the client and where a failed call stopped.</p>
<h2>Value mappings</h2>
<table><thead><tr><th>FlatBuffers</th><th>TypeScript</th><th>Rust</th></tr></thead><tbody>
${[["long / ulong","bigint","i64 / u64"],["8–32 bit integers","number","Same width and sign"],["float / double","number","f32 / f64"],["bool","boolean","bool"],["Required string","string","String"],["Required [ubyte]","Uint8Array","Vec&lt;u8&gt;"],["Nullable field","T | null","Option&lt;T&gt;"]].map(row=>"<tr>"+row.map(v=>"<td>"+v+"</td>").join("")+"</tr>").join("")}
</tbody></table>
<p>Omitted scalars take their schema defaults. A missing optional vector is null, distinct from an empty array. Structs require every member. A union of tables uses a tagged object with type and value.</p>
<p>See the <a href="${repo}/blob/v0.1.0-beta.1/tests/integration/scalars/schema.fbs">scalar and compound fixture</a>. Fixed arrays, bit flags, 64-bit enums, vectors of unions, non-table union variants, streaming and custom RPC attributes are unsupported.</p>
<h2>Handle failures explicitly</h2>
<p>The generated createClient factory provides throwing and result-returning methods over the same connection. Here the connection points to a Notes service.</p>
${code("TypeScript · inside an async function",`const client = createClient(connection.call);
const result = await client.safe.notes.get(
  { key: "hello" }, { timeoutMs: 2000 }
);
if (result.ok) console.log(result.value.text);
else console.error(result.error);`)}
<ul><li><strong>Before send</strong> — wrong types and missing required values raise TypeError. Overflow, fractional integers and non-finite floats raise RangeError.</li>
<li><strong>Remote errors</strong> — inspect RpcError.remoteCode. Notebook uses 1000 for missing notes, 1001 for duplicates and 1003 for denied writes. These codes belong to the example.</li>
<li><strong>After receipt</strong> — structural verification can still reject the payload. Validate domain rules separately.</li></ul>
<h2>Keep generated code current</h2>
<p>Run this from the tutorial directory to check existing bindings without rewriting them. Offline mode requires a local or cached compiler.</p>
${shell("flat-rpc generate schema.fbs --ts generated --check --offline")}
<p>Further reading · <a href="${repo}/blob/v0.1.0-beta.1/crates/flat-rpc-server/README.md">Rust dispatch</a> · <a href="${repo}#observe-calls">Observability</a> · <a href="${notes}/perf">Performance measurements</a></p>`]
];

for (const file of ["style.css","copy.js"]) copyFileSync(file,out+file);
writeFileSync(out+".nojekyll","");
for (const [i,[slug,label,title,body]] of pages.entries()) {
  const next = pages[i+1] ?? pages[0];
  writeFileSync(out+slug+".html",`<!doctype html>
<html lang="en"><head><meta charset="utf-8"><meta name="viewport" content="width=device-width, initial-scale=1">
<title>${title} | flat-rpc</title><link rel="stylesheet" href="style.css"><script defer src="copy.js"></script></head>
<body><header><div><a class="brand" href="index.html"><svg width="32" height="32" viewBox="0 0 32 32" aria-hidden="true"><path fill="#f65a26" d="M1 9 16 1l15 8-15 8zM1 16l4-2 11 6 11-6 4 2-15 8zM1 23l4-2 11 6 11-6 4 2-15 8z"/></svg>flat-rpc</a><a href="${repo}/releases/tag/v0.1.0-beta.1">v0.1.0-beta.1</a><a href="${repo}">GitHub ↗</a></div></header>
<div class="layout"><nav aria-label="Documentation">
<small>Documentation</small>
${pages.map(([id,text],j)=>`<a href="${id}.html" ${i===j?'aria-current="page"':''}>${text}</a>`).join("")}
<small>Packages</small><a href="https://crates.io/crates/flat-rpc">crates.io ↗</a><a href="https://www.npmjs.com/package/flat-rpc">npm ↗</a></nav>
<main><small>0${i+1} &nbsp; / &nbsp; ${label}</small><h1>${title}</h1>${body}
<footer><a href="${next[0]}.html">${next[1]} →</a></footer></main></div></body></html>`);
}
