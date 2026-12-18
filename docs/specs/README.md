# Unary RPC specifications

The [0.2 parity design](08-parity.md) extends the preview contracts below. See [role selection](../adr/0008-role-parity.md), [host boundaries](../adr/0009-portable-hosts.md) and the [implementation backlog](../parity-backlog.md).

**Design targets.** These specs describe upcoming work. The [process test](../../examples/notes/test.mjs) checks serialization. The [browser test](../../examples/notes/browser.mjs) exercises two persistent client connections against the same Rust listener.

## Published beta scope

- Start with Rust and TypeScript. Use shared conformance fixtures for future languages. Defer a generator plugin system.
- Deliver high-level typed calls first. Preserve access to serialized payloads at the runtime boundary so a low-level API can follow if benchmarks justify it.
- Support browser-initiated unary calls in the preview. Keep the design open to events, subscriptions and calls in either direction. See [component boundaries](../adr/0001-independent-rpc-components.md) and [standard schemas](../adr/0002-standard-flatbuffers-contracts.md).

## Release scenario

Open a single socket. Start Get and Exists for the same key. Hold Get until Exists returns, then release it. Check the note text and existence flag. Request an absent note and receive a typed error. Read the original note again without reconnecting. A second client must be able to run the same scenario with overlapping IDs.

## Workstreams

| Area | Scope | Depends on | Evidence to merge |
| --- | --- | --- | --- |
| 1 | [Frame codecs](01-wire.md) | Existing notes bindings | Shared binary fixtures pass in Rust and TS |
| 2 | [Client call lifecycle](02-client.md) | 1 | Fake clock and in-memory transport tests |
| 3 | [Server dispatch](03-server.md) | 1 | Concurrent handler and overload tests |
| 4 | [Generated contracts](04-codegen.md) | 2, 3 | Two services compile and exchange verified payloads |
| 5 | [Browser integration](05-browser.md) | 4 | Release scenario passes in CI |
| 6 | [Packaging and migration](06-distribution.md) | 4, 5 | Clean installs, schema matrix and migration checks |
| 7 | [Preview qualification](05-browser.md#preview-gate) | 6 | Failure and load report, compatibility matrix, quickstart |

Introduce the [workspace layout](06-distribution.md#workspace) incrementally from the first slice. Each PR keeps the process adapter test passing. Add a failing acceptance test before implementing the behavior. Update the relevant spec when a design choice changes and record the reason. A checkbox represents verified behavior.

## Preview boundaries

- **Framing.** Use the [aligned header](01-wire.md) and remeasure route-free replies with the structured error table.
- **Trust.** Validate both peers before processing untrusted input. Exercise malformed replies against both caller implementations.
- **Release.** Follow the [quality gates](07-quality.md) and [implementation backlog](../parity-backlog.md). Workstreams can span several PRs.
- **Scope.** The original preview exercises browser-to-Rust calls. In 0.2 each connection retains one caller side and one responder side across all language pairings. Defer streaming, server push, remote cancellation and legacy wire bridging. WebSocket reconnection is opt-in. [Calls are never replayed](../adr/0005-reconnect-without-replay.md). Authentication belongs to the host application. The local demo binds to loopback.

Return to the [roadmap](../../ROADMAP.md) for pilot, benchmarking, and 1.0 criteria.
