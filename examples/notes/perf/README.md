# Browser performance baseline

From the repository root, follow the [Notes prerequisites](../QUICKSTART.md) and run

```sh
sh examples/notes/check.sh --browser
sh examples/notes/perf/check.sh
```

Set `BROWSER_CHANNEL=chrome` for both commands to use installed Chrome. The first builds the compiler, client and browser dependencies. The second builds the release-mode [Rust echo server](../examples/benchmark.rs), runs Chromium and writes `examples/notes/target/performance.json`. [Reference data](baseline.json) includes individual latency samples rounded to microseconds, unrounded summary statistics and versions. CI logs median throughput deltas against that file. A positive delta means higher throughput. Compare machines cautiously.

## Reference run

Apple M4, 10 logical cores, Darwin 25.5.0 arm64, Chrome 158.0.8127.109, Node 26.15.1, Rust 1.100.1, flatc 26.12.11, FlatBuffers JS 25.9.23, Playwright 1.66.0. Both endpoints use loopback binary WebSockets with TCP_NODELAY. Runs exclude connection setup.

### Load gate

Seed 912559 drives a 32-bit linear congruential generator. Every tenth residue (state modulo 10 equals zero) selects an unknown route. In 500 sequential batches of 20 calls, 8,948 echoes matched byte for byte and 1,052 returned UnknownMethod. Zero unexpected results. The pending map peaked at 20 of 32 and ended at zero before close. Browser bufferedAmount sampled immediately after each send peaked at 1,520 bytes of 4 MiB. This measures the browser send queue only. Throughput was 63,652 calls/s. Latency was 150 µs p50, 260 µs p95, 605 µs p99 and 1,445 µs maximum.

CI fails on a wrong result, leaked entry, observed queue or concurrency violation, timeout or call exceeding the 2 s deadline plus 250 ms scheduling tolerance. A separate 120 s watchdog closes the browser on a stalled run. These checks cover one connection and the configured schedule.

### Format comparison

Each format echoes the same [logical sample](../bench.fbs). Small has a label, nested adds one child, and large carries integers 0 through 16,383. Eight calls run together. Each trial warms up with 32 calls, then measures 800 calls for small and nested or 128 for large. Three trials rotate format order. The table gives medians across trials. Spread is the throughput range divided by its median.

| Shape | Format | p50/p95/p99 µs | Calls/s | Spread | Encode/decode µs | Round-trip bytes |
|---|---|---:|---:|---:|---:|---:|
| Small | Typed JSON | 90/135/200 | 57,554 | 5% | 0.61/0.52 | 84 |
| Small | Raw FlatBuffers | 90/145/185 | 52,545 | 21% | 1.35/0.51 | 88 |
| Small | flat-rpc | 105/150/205 | 48,544 | 5% | 1.32/1.14 | 128 |
| Nested | Typed JSON | 85/125/175 | 59,590 | 13% | 0.61/0.62 | 110 |
| Nested | Raw FlatBuffers | 85/120/180 | 58,373 | 9% | 1.93/0.75 | 152 |
| Nested | flat-rpc | 95/135/215 | 50,157 | 1% | 1.78/1.44 | 192 |
| Large | Typed JSON | 2780/3235/3290 | 1,743 | 6% | 123.09/75.70 | 174,470 |
| Large | Raw FlatBuffers | 2560/3440/4200 | 1,876 | 6% | 59.18/161.37 | 131,160 |
| Large | flat-rpc | 3815/5310/5455 | 1,267 | 1% | 78.63/387.77 | 131,200 |

The large flat-rpc sample used about 25% fewer bytes than JSON and handled about 27% fewer calls per second. Its response path is the first place to profile. The measurements include verification and unpacking together, so they cannot isolate the cost of either.

Rust echoes opaque bodies. JSON and raw FlatBuffers use ordered FIFO replies. Only flat-rpc performs routing, ID correlation, deadlines and generated client verification. JSON types are compile-time only. Encode and decode are mean browser wall times per trial around the transport call, including promise scheduling on return. The wire count sums WebSocket message payloads in both directions, excluding WebSocket headers, TCP and TLS. No allocation counts are available because the harness has no per-call allocator instrumentation in Chromium or Rust.

Minified esbuild 0.28.2 browser entry sizes are 590 bytes for JSON, 12,352 for raw FlatBuffers and 20,418 for flat-rpc. These cover the exported codec or generated client plus connection runtime. They exclude the common socket driver and measurement code.

### Proposed budgets

Keep correctness gates blocking. For a fixed runner, investigate a median flat-rpc throughput drop above 15% repeated in two runs (observed spread up to 5%), or a minified client above 23 KiB. Reassess after ten comparable runs before enforcing speed thresholds. Shared CI hosts and the reference laptop differ, so cross-host deltas are informational.
