# Rust wire codec

From the repository root, run `cargo test --locked -p flat-rpc-core` with flatc 26.12.11 on PATH or set FLATC to its absolute path. Cargo generates the framework error reader from the shared schema at build time.

```rust
use flat_rpc_core::{Frame, Kind, DEFAULT_LIMIT};
let request = Frame { id: 1, kind: Kind::Request("notes.Notes.Get"), body: payload };
let bytes = request.encode(DEFAULT_LIMIT)?;
let decoded = Frame::decode(&bytes, DEFAULT_LIMIT)?;
```

The decoded route and body borrow the frame bytes. Both directions check framing and structured errors. The service layer verifies application payloads against the selected table and the connection layer enforces direction and call ID sequencing.
