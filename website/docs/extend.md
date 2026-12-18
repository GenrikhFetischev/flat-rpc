---
title: Add a preview operation
---

<p class="intro">Extend the project from the first tutorial. Return just the first word of the note without changing the existing Get behavior.</p>

## Reuse the same tables

<p>Insert this declaration below Exists inside <code>rpc_service Notes</code> in schema.fbs.</p>

~~~ schema.fbs · addition
  Preview(NoteKey):Note;
~~~

<p>Regenerate the client and run Cargo’s type checker. Expect a missing <code>preview</code> implementation on Store. That compiler error tells you exactly which handwritten code needs to change.</p>

~~~ Terminal · Check trait
flat-rpc generate schema.fbs --ts generated
cargo check
~~~


## Implement the new trait method

<p>Place this inside <code>impl Notes for Store</code>. Calling Get shares its missing-key behavior. The question mark propagates that error before we touch the text.</p>

~~~ src/main.rs · addition
    async fn preview(
        &self,
        ctx: &flat_rpc_server::CallContext,
        request: NoteKeyT,
    ) -> Result<NoteT, RpcError> {
        let mut note = self.get(ctx, request).await?;
        note.text = note.text.as_deref()
            .and_then(|s| s.split_whitespace().next())
            .map(str::to_owned);
        Ok(note)
    }
~~~


## Check both results


~~~ client.mjs · append
console.log((await notes.preview(key)).text);
console.log((await notes.get(key)).text);
~~~


~~~ Terminal · Run preview
cargo build
node_modules/.bin/tsc --strict --module nodenext --target es2022 --outDir dist generated/rpc.ts
node client.mjs
~~~


~~~ Last four lines
notes.Notes.Preview
Hello
notes.Notes.Get
Hello from Rust
~~~

<p>Preview and Get share the same request and response types. Their routes are different. In an authenticated service, include the new route in your access policy and test both allowed and denied calls.</p>
