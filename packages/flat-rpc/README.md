# TypeScript wire codec

From the repository root, run `npm ci --ignore-scripts` and `npm test`. The workspace builds a browser-compatible module without runtime dependencies.

```ts
import { encode, decode } from "./dist/wire.js";

const bytes = encode({ id: 1, kind: "request", route: "notes.Notes.Get", body: payload });
const frame = decode(bytes);
```

Both functions accept an optional second argument setting the maximum total size in bytes (default 1 MiB). Invalid framing or malformed framework errors throw RangeError. The returned body borrows the input when aligned. Keep the input immutable while using it. Dispatch must verify application tables and the connection must enforce direction and call ID sequencing.
