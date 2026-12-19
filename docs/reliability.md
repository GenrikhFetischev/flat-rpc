# Reliability checks

The [Reliability workflow](../.github/workflows/reliability.yml) runs bounded Node properties and a short endurance calibration on pull requests. At 01:11 UTC and on manual dispatch it also runs seeded mutation fuzzing and a separate endurance job. Both jobs archive `target/reliability/` even when an assertion fails.

From the repository root with the pinned Node version and Rust toolchain, run

```sh
npm ci --ignore-scripts
npm run build -w flat-rpc
cargo build --locked -p flat-rpc-cli
target/debug/flat-rpc flatc
node --test tests/reliability/*.test.mjs
node tests/reliability/run.mjs pr
```

## Properties and regressions

The PR seed is 93. Each of 64 iterations checks a generated recursive Drawing round trip and frame limits, mutates a nested payload and a request or golden error frame, and exercises caller IDs near exhaustion with a one-call limit. Operations race replies against local cancellation, timeout and disconnect, including late delivery. Two random valid schemas also go through generation and read-only output checks. Malformed inputs may fail validation. Accepted frames must round trip byte for byte and accepted drawings must preserve their decoded value. These tests exercise the Node runtime and generated TypeScript bindings.

The longer job uses 20,000 iterations and 200 schemas. Replay with `node tests/reliability/run.mjs fuzz SEED` using the integer from the archived properties directory's `report.json`. Each run records case counts, Node version and process peak RSS. On property failure the runner saves the original case and then tries progressively smaller chunk deletions that preserve the error name and message. Copy the resulting `failure.json` into `tests/reliability/regressions/` under a descriptive JSON filename. Run the PR command before and after the fix and commit the fixture with the fix. All files there replay before new cases. Shrinking is best effort and requires a catchable failure.

## Endurance

The reference environment is an isolated Ubuntu 24.04 GitHub-hosted runner with the repository Node pin. Keep benchmarks off this runner. For a short local check use `node tests/reliability/endurance.mjs smoke`. To reproduce the long run allow at least 8,192 open file descriptors and run `node tests/reliability/endurance.mjs nightly`.

| Scenario | Smoke | Nightly |
| --- | ---: | ---: |
| Sequential unary calls | 256 | 100,000 |
| Batches at configured capacity | 64 × 4 | 1,563 × 64 |
| Simultaneous WebSockets | 8 | 1,000 |
| Drops followed by automatic reconnection | 2 | 1,000 |
| Local cancellations after sending | 128 | 100,000 |
| Sustained traffic | 300 ms | 30 min |

Each run measures sequential throughput on the current machine. Sustained traffic targets half that rate, capped at 2,000 calls/s in roughly 20 ms batches. The report includes actual counts and durations. Connection scenarios use a loopback Node WebSocket responder. The other scenarios use the in-memory transport and an echo method to isolate runtime overhead. Two additional calls check recovery after cancellations and establish the first session before reconnection.

Review `smoke.json` or `nightly.json` for hardware, plan, measured throughput inputs, responder outcomes, sampled peaks and final cleanup. Process RSS uses the OS high-water mark with a 512 MiB safety ceiling. Heap, external memory, connection, call and buffer peaks are sampled and can miss brief spikes. Cleanup requires zero pending calls, active calls, buffered bytes, responder connections and tracked sockets. A partial report identifies the interrupted scenario. These results cover a single Node process including both peers.
