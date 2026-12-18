---
title: Types and failure modes
---

<p class="intro">Check how a schema maps to the client and where a failed call stopped.</p>

## Value mappings

<table><thead><tr><th>FlatBuffers</th><th>TypeScript</th><th>Rust</th></tr></thead><tbody>
<tr><td>long / ulong</td><td>bigint</td><td>i64 / u64</td></tr><tr><td>8–32 bit integers</td><td>number</td><td>Same width and sign</td></tr><tr><td>float / double</td><td>number</td><td>f32 / f64</td></tr><tr><td>bool</td><td>boolean</td><td>bool</td></tr><tr><td>Required string</td><td>string</td><td>String</td></tr><tr><td>Required [ubyte]</td><td>Uint8Array</td><td>Vec&lt;u8&gt;</td></tr><tr><td>Nullable field</td><td>T | null</td><td>Option&lt;T&gt;</td></tr>
</tbody></table>
<p>Omitted scalars take their schema defaults. A missing optional vector is null, distinct from an empty array. Structs require every member. A union of tables uses a tagged object with type and value.</p>
<p>See the <a href="https://github.com/GenrikhFetischev/flat-rpc/blob/v0.1.0-beta.1/tests/integration/scalars/schema.fbs">scalar and compound fixture</a>. Fixed arrays, bit flags, 64-bit enums, vectors of unions, non-table union variants, streaming and custom RPC attributes are unsupported.</p>

## Handle failures explicitly

<p>The generated createClient factory provides throwing and result-returning methods over the same connection. Here the connection points to a Notes service.</p>

~~~ TypeScript · inside an async function
const client = createClient(connection.call);
const result = await client.safe.notes.get(
  { key: "hello" }, { timeoutMs: 2000 }
);
if (result.ok) console.log(result.value.text);
else console.error(result.error);
~~~

<ul><li><strong>Before send</strong> — wrong types and missing required values raise TypeError. Overflow, fractional integers and non-finite floats raise RangeError.</li>
<li><strong>Remote errors</strong> — inspect RpcError.remoteCode. Notebook uses 1000 for missing notes, 1001 for duplicates and 1003 for denied writes. These codes belong to the example.</li>
<li><strong>After receipt</strong> — structural verification can still reject the payload. Validate domain rules separately.</li></ul>

## Keep generated code current

<p>Run this from the tutorial directory to check existing bindings without rewriting them. Offline mode requires a local or cached compiler.</p>

~~~ Terminal
flat-rpc generate schema.fbs --ts generated --check --offline
~~~

<p>Further reading · <a href="https://github.com/GenrikhFetischev/flat-rpc/blob/v0.1.0-beta.1/crates/flat-rpc-server/README.md">Rust dispatch</a> · <a href="https://github.com/GenrikhFetischev/flat-rpc#observe-calls">Observability</a> · <a href="https://github.com/GenrikhFetischev/flat-rpc/tree/v0.1.0-beta.1/examples/notes/perf">Performance measurements</a></p>
