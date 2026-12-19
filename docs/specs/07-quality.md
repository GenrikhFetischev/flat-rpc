# 07 · Quality and releases

## Review policy

Work from a GitHub ticket on a separate branch and PR per slice. Use /tdd to start with a failing behavioral test, make it pass and refactor. Use /code-review against the branch base and ticket before merge. Review behavior and risk without a blanket coverage threshold. Include a runnable example for every public feature.

| Layer | Evidence |
| --- | --- |
| Unit | Deterministic clock, state transitions and boundary cases |
| Contract | Compile generated Rust and strict TS consumers against supported schemas |
| Conformance | Both languages consume the same valid and malformed fixtures |
| Integration | Real Rust server and TypeScript client over one socket |
| End-to-end | Browser exercises Notes and failure recovery in CI |

Property-test round trips and resource bounds. Fuzz binary decoders and turn minimized failures into permanent regression fixtures.

## Preview gates

- [ ] Treat both peers as untrusted. Bound parsing work and storage, validate frames and supported payloads before dispatch or unpacking, and sanitize errors. Test truncated tables, invalid vector lengths, nesting limits and invalid error details. Opaque details require application validation before decoding.
- [ ] Demonstrate authentication and authorization hooks. Document host responsibility for TLS, identity and access policy. Test rejection before handler execution.
- [x] Expose optional request, response and error instrumentation. Integrate Rust tracing and assess OpenTelemetry interoperability. Verify no payload logging or outbound telemetry by default and no required collector.
- [ ] Complete the [browser and load checks](05-browser.md). Benchmark typed JSON, raw FlatBuffers and flat-rpc over equivalent WebSockets with identical data and concurrency. Measure small messages, nested records and large vectors. Record latency percentiles, throughput, serialization and deserialization time, allocations, wire bytes and browser bundle size. Document where a metric cannot be collected.
- [ ] Publish reproducible commands, versions, hardware and raw results. Show deltas in CI. Set budgets after measuring run-to-run variance.
- [ ] Ship Markdown quickstart, protocol reference, error handling, migration guide, support matrix and executable Notes CRUD examples. Keep the two-method fixture as a fast regression test. Add a documentation site once APIs settle.

## Current CI coverage

The [Check workflow](../../.github/workflows/check.yml) covers the [published beta roles](../distribution.md#legacy-gates) on Ubuntu with the repository Node pin. Each row includes the preceding checks.

| Event | Evidence |
| --- | --- |
| Pull request | Rust and TypeScript tests, flatc installation and offline reuse, generation, Notes conformance, installation rehearsal and registry dry runs |
| Push to main | Chromium WebSocket integration |
| Nightly at 03:23 UTC | Seeded load and format benchmarks in Chromium |
| Published release | Repeat the complete suite for the release revision via workflow_call before registry approval and uploads |

Use `required` for branch protection. It runs even after upstream failures and requires explicit success from Notes, TypeScript and packaging. Run `node --test scripts/ci.test.mjs` to exercise event selection and simulate failed, cancelled, skipped and missing results.

The separate [Reliability workflow](../reliability.md) runs bounded Node properties and calibration on PRs, with longer mutation fuzzing and endurance runs nightly.

The [target matrix](08-parity.md#supported-environments-and-consumers-q86q88-q91) still needs more hosts and browsers, dependency compatibility, native installs and independent upgrades. Track recovery and registry verification in [#60](https://github.com/GenrikhFetischev/flat-rpc/issues/60).

## Release train

Each row adds a gate to the previous one. Package versions are independent of wire v1.

| Version | Exit evidence |
| --- | --- |
| 0.1.0-alpha.1 | Compiler fixture and cross-language frame conformance |
| 0.1.0-alpha.2 | Persistent WebSocket calls and failure recovery |
| 0.1.0-alpha.3 | Generated public APIs, CLI and Cargo build integration |
| 0.1.0-beta.1 | Complete preview gates and documented compatibility matrix |
| 0.2.0-alpha.N | Resumable releases and documented incremental parity work |
| 0.2.0-beta.N | Feature-complete parity under qualification against the published beta |
| 0.2.0 | [Supported release checklist](08-parity.md#supported-release-checklist-q104), clean installs, upgrade guide and release owner |
| 1.0.0 | External pilot and compatible independent client/server upgrades |

New experimental alpha APIs may change. Preserve the published beta contracts and escalate exceptions for review. Document changes and tighten compatibility checks during beta. Before distributing artifacts, include both license texts and MIT OR Apache-2.0 metadata. Verify third-party notices separately. A release gate does not publish artifacts.

After Notes, demonstrate chat when events are available, a multiplayer example for high-frequency updates, then file transfer once streaming is supported.
