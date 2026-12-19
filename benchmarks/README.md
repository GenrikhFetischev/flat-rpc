# WebSocket echo benchmark

Run from the repository root with Rust, the repository Node version and npm.
Use a quiet machine. The CLI provisions flatc on first use.

```sh
cargo build --locked -p flat-rpc-cli
npm ci
npm run build -w flat-rpc
npm ci --prefix benchmarks
benchmarks/node_modules/.bin/playwright install chromium --only-shell
node benchmarks/test.mjs
node benchmarks/run.mjs > results.json
node benchmarks/report.mjs results.json
```

[Raw baseline](baseline.json) includes hardware, versions and all 15,000 timed calls.
The [workflow](../.github/workflows/benchmarks.yml) exercises five calls after one warmup on PRs.
Nightly and manual runs publish raw JSON and a summary with throughput changes.
Compare repeated runs on matching hardware before attributing changes to code.
There are no performance thresholds.

## Local observations

| Encoding | Small calls/s | Nested calls/s | Vector calls/s | Vector p50 / p95 / p99 µs |
|---|---:|---:|---:|---:|
| flat-rpc | 12034 | 12547 | 699 | 1300 / 2000 / 2700 |
| JSON | 15552 | 15432 | 1315 | 700 / 1100 / 1600 |
| Raw FlatBuffers | 13661 | 15504 | 1191 | 800 / 1100 / 1300 |
| MessagePack | 15385 | 16920 | 1527 | 600 / 1000 / 1800 |
| Protocol Buffers | 15848 | 16978 | 1474 | 600 / 800 / 1500 |

The largest flat-rpc slowdown relative to raw FlatBuffers occurred on the vector
(41% fewer calls/s with the same 65,568-byte body). The comparison includes
generated validation, vector materialization, routing and call tracking. It
cannot isolate their individual costs. This is the first baseline, so there is
no historical regression estimate.

## Method and limitations

The JSON codec uses the generated Item input contract at compile time. JSON parsing does not validate the shape at runtime.

- Headless Chromium calls Node on IPv4 loopback via binary WebSockets without
  compression or TLS. Each case gets a fresh page and one persistent connection,
  one outstanding call, 100 warmups and 1,000 timed calls. Both sides decode
  into objects and re-encode for echo. The generated caller and official Node
  adapter handle flat-rpc. Other formats use a single implicit route on ws.
- Fixed table order, then small, nested and vector within each format. The same
  id 42 accompanies an empty array, a child with Unicode text and three integers,
  or integers 0 through 16,383. Absent children can decode as null or undefined.
  Warmups and the last timed response are checked. Fixed order, process reuse,
  GC and JIT can affect results. No WAN, contention or sustained load is modeled.
- Round trips include caller serialization through reply decoding. Nearest-rank
  percentiles use rounded microseconds. Browser clock quantization (~100 µs here)
  produces zeros and ties. Prefer aggregate throughput for short calls.
- Encode and decode are separate Node batch means using a monotonic clock and
  the same warmup and sample counts. They use responder body codecs including
  generated request verification where applicable. RSS is a post-case snapshot
  of the shared Node process including harness and retained memory. Per-call
  allocations and browser memory are unavailable without additional profiling.
- Request and reply sizes reconstruct binary messages from the encoded fixture,
  including flat-rpc framing and excluding WebSocket headers, masking and TCP.
  Generated size sums TypeScript for both roles including tables, tables alone
  for raw FlatBuffers, and zero for runtime codecs (including reflective Protobuf).
  Bundle size measures minified uncompressed esbuild caller JS with dependencies.
