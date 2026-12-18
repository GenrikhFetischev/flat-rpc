# Run Notes in Chromium

For the interactive editor and Rust CLI with a choice of Rust or Node responder, see [Notes Workspace](workspace/README.md).

Use stable Rust, Node 26.15.1 with npm, and curl or a local flatc 26.12.11. Start at the repository root.

```sh
sh examples/notes/check.sh --browser
```

The first run downloads dependencies and the Chromium headless shell. To use installed Chrome instead, prefix the command with `BROWSER_CHANNEL=chrome`. The script generates both bindings, type-checks the clients, starts a loopback listener and runs two isolated browser sessions. Expect `two browser clients exercise Notes CRUD, authorization and recovery` and zero failures. The browser and server exit automatically.

## Follow one note

[crud.fbs](crud.fbs) defines the four methods. [check.sh](check.sh) generates the clients and dispatchers under `generated/crud`. [The listener](examples/websocket.rs) registers the [Rust handlers](examples/websocket/notebook.rs). The [browser test](browser.mjs) supplies the connection and exercises both roles. A normal writer session uses these calls.

```ts
import { createNotebookClient } from "./generated/crud/rpc.js";

const book = createNotebookClient(connection.call);
const key = { key: "today" };
await book.create({ ...key, text: "first" });
const saved = await book.get(key);
await book.update({ ...key, text: saved.text + " draft" });
await book.delete(key);
```

The in-memory notebook is shared across connections and disappears on shutdown. Missing keys return application code 1000, duplicates 1001 and denied writes 1003. Check `RpcError.remoteCode` for these codes. A reader can fetch notes but the server layer blocks all writes before payload dispatch.

The loopback fixture checks the browser origin and accepts fixed demo cookies. Anyone can forge them. A deployed host must provide TLS, authenticate sessions and enforce its own access policy. Keep the fault injection path and shared test store out of production.

Cancellation via `{ signal: controller.signal }` stops local waiting. A write may still commit. On `/drop-create-reply` the fixture closes the socket after saving the note. The client sees `Disconnected` with `outcomeUnknown` set, waits for the next open event and reads the key. It never automatically retries the write.

## Try adding a third method

Use the smaller [two-method fixture](schema.fbs) for this exercise. After running the browser check, make a scratch copy from the repository root.

```sh
mkdir -p target/try-notes
cp examples/notes/schema.fbs target/try-notes/schema.fbs
```

Open `target/try-notes/schema.fbs`. Inside `rpc_service Notes`, add this line below `Exists`.

```fbs
  Preview(NoteKey):Note;
```

Regenerate and inspect the method signatures.

```sh
target/debug/flat-rpc generate target/try-notes/schema.fbs --rust target/try-notes/generated --ts target/try-notes/generated
grep 'async.*preview' target/try-notes/generated/rpc.rs target/try-notes/generated/rpc.ts
```

Look for Rust's `async fn preview` and TypeScript's `async preview`. The new method reuses the same request and response tables as Get. The route is `notes.Notes.Preview`. This exercise only generates bindings. To serve a new method, implement the generated trait method in your handwritten handler and update authorization and tests. Leave generated files untouched.
