# Notes Workspace

Use stable Rust, Node with npm (see the repository's `.node-version`), and curl or flatc 26.12.11. From the repository root, choose a responder.

```sh
sh examples/notes/workspace/run.sh rust
# Or run the same app against JavaScript
sh examples/notes/workspace/run.sh node
```

The launcher installs locked dependencies, generates both roles in both languages from [desk.fbs](desk.fbs), and prints the browser URL followed by the RPC port. Keep that terminal open. Open the URL, choose Ada and create a note. Search matches a case-sensitive substring of the title or text. Choose Leo and try creating a note with the same title. The inspector shows the rejected call. Change the title and submit again to recover.

## Use the same responder from Rust

From another terminal at the repository root, enter the **second number** from the launcher when prompted.

```sh
cd examples/notes
read -r port
export NOTES_TOKEN=ada-demo
target/debug/examples/notes "$port" create Trip 'Pack a map'
target/debug/examples/notes "$port" get Trip
target/debug/examples/notes "$port" update Trip 'Pack a compass'
target/debug/examples/notes "$port" search compass
NOTES_TOKEN=leo-demo target/debug/examples/notes "$port" get Trip
target/debug/examples/notes "$port" delete Trip
```

Look for the private note error on Leo's call. The CLI writes note data to stdout and route, result and elapsed time to stderr. Use Search with an empty query in the browser to refresh after CLI writes. Restarting either responder clears all notes. Each process owns its own store.

## Demo limits

Both responders listen on loopback and accept browser requests only from the launcher's origin. The native CLI omits Origin. Each method authenticates a fixed, publicly known demo token carried in its request. Anyone running the app can act as either user. Use sample data only. Real deployments need confidential transport and a real identity provider. The inspector omits request bodies, but the unencrypted frames contain tokens and text.

Titles are globally unique, so an authorization error reveals that a title exists. Each user can search, read, update and delete only their own notes. The workspace holds at most 100 notes with single-line titles of 1–100 UTF-8 bytes and text of up to 4096 bytes.

## Verify both hosts

```sh
sh examples/notes/workspace/run.sh test
```

This installs headless Chromium unless you set `BROWSER_CHANNEL=chrome`. The [test](test.mjs) drives Chromium and the Rust binary against fresh Rust and Node responders. Screenshots at 390 and 1280 pixels are saved in `examples/notes/target`.
