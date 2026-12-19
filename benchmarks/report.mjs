import { readFileSync } from "node:fs";
import baseline from "./baseline.json" with { type: "json" };
const run = JSON.parse(readFileSync(process.argv[2]));
console.log(
  "Throughput changes use the checked-in local baseline. Hardware and software differences can dominate.\n",
);
console.log(JSON.stringify(run.environment) + "\n");
console.log(
  "| Format | Shape | Calls/s | Change | p50 µs | p95 µs | p99 µs | Encode µs | Decode µs | Body B | Request B | Reply B | RSS MiB | Generated B | Bundle B |",
);
console.log("|---".repeat(15) + "|");
for (const r of run.rows) {
  const old = baseline.rows.find(
    (b) => b.format === r.format && b.shape === r.shape,
  );
  console.log(
    "| " +
      [
        r.format,
        r.shape,
        Math.round(r.callsPerSecond),
        ((r.callsPerSecond / old.callsPerSecond - 1) * 100).toFixed(1) + "%",
        r.p50,
        r.p95,
        r.p99,
        r.encodeUs.toFixed(2),
        r.decodeUs.toFixed(2),
        r.payloadBytes,
        r.requestBytes,
        r.replyBytes,
        (r.rssBytes / 1048576).toFixed(1),
        r.generatedBytes,
        r.bundleBytes,
      ].join(" | ") +
      " |",
  );
}
