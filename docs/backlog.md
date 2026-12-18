# Implementation backlog

The [0.2 implementation backlog](parity-backlog.md) supersedes the original release sequence below. Carry E1 and E2 evidence into G9.5. No separate supported 0.1.0 release is planned. F still requires independent external validation after parity.

Each original release heading is a proposed GitHub parent issue. Each row is a child issue with its own acceptance check. IDs are local planning references. Convert dependencies to GitHub issue numbers at publication. Every parent after A also requires the preceding release gate to close before release. Earlier work can proceed when its own blockers clear.

Use the [quality policy](specs/07-quality.md) for all tickets. Start only unblocked tickets. Mark fully specified implementation tickets ready-for-agent, human decisions ready-for-human and unresolved requirements needs-info. Keep parent issues open until all children and release checks pass.

## A · 0.1.0-alpha.1 · Compiler and protocol

[Wire contract](specs/01-wire.md) · [Workspace](specs/06-distribution.md)

| ID | Ticket | Blocked by | Acceptance |
| --- | --- | --- | --- |
| A1 | Establish the reproducible compiler baseline | — | Clean checkout builds both adapters and passes the Notes process test in hosted CI |
| A2 | Freeze canonical protocol fixtures | A1 | Document Get, Note, Exists and structured error bytes, invalid cases, alignment and revised sizes |
| A3 | Implement Rust frame codec | A2 | Decode and re-encode canonical frames, reject malformed headers and enforce size bounds |
| A4 | Implement TypeScript frame codec | A2 | Pass the same cases including shifted views and aligned vector access |
| A5 | Run cross-language conformance | A3, A4 | Each writer feeds the opposite reader. Verify semantic payload equality and exact header bytes |

## B · 0.1.0-alpha.2 · Persistent calls

[Client](specs/02-client.md) · [Server](specs/03-server.md) · [Browser](specs/05-browser.md)

| ID | Ticket | Blocked by | Acceptance |
| --- | --- | --- | --- |
| B1 | Correlate client calls | A4 | Reverse replies, race abort and timeout, exhaust IDs and assert no leaked entries |
| B2 | Bound concurrent server dispatch | A3 | Hold Get while Exists completes, reject excess work, isolate failures and release handlers on close |
| B3 | Connect browser and server adapters | A5, B1, B2 | Run the two-client release scenario over real sockets in CI, including a failed call followed by success |
| B4 | Recover connections without replay | B3 | Simulate a lost write reply, backoff, manual close and a stale callback after ID reuse |

## C · 0.1.0-alpha.3 · Public APIs and tooling

[Generated contracts](specs/04-codegen.md) · [Distribution](specs/06-distribution.md)

| ID | Ticket | Blocked by | Acceptance |
| --- | --- | --- | --- |
| C1 | Resolve one shared BFBS service model | A1 | Test multiple services, included types, route stability and collision diagnostics |
| C2 | Generate plain TS clients | C1, B1 | Unified and individual clients compile. Throwing and safe calls share one interceptor path |
| C3 | Generate Rust services and context | C1, B2 | One service runs via builder and standalone router. Verify typed identity isolation and document Tower feasibility |
| C4 | Resolve and verify flatc | A1 | Test path precedence, checksum failures and warm and cold offline caches |
| C5 | Unify CLI and Cargo generation | C2, C3, C4 | Compare build.rs, CLI and TOML outputs. Check mode reports stale files without writing |

## D · 0.1.0-beta.1 · Preview qualification

[Schema matrix](specs/04-codegen.md#preview-schema-matrix) · [Quality gates](specs/07-quality.md#preview-gates)

| ID | Ticket | Blocked by | Acceptance |
| --- | --- | --- | --- |
| D1 | Exercise scalar and byte mappings | C5 | Round trip bigint extrema, byte vectors, defaults, required and nullable fields |
| D2 | Exercise compound schemas | D1 | Cover nested records, enums, structs, unions and vectors. Reject unsupported features before writing |
| D3 | Validate incoming data on both peers | D2, B3 | Malformed payloads never reach business logic or unchecked unpackers. Add property tests and fuzz regressions |
| D4 | Add opt-in observability | B3, C3 | Test lifecycle signals, Rust tracing and disabled telemetry. Record OpenTelemetry assessment |
| D5 | Extend Notes to CRUD and document it | B4, C5 | Run CRUD in Chromium with access checks, cancellation and lost-reply recovery. Verify quickstart with a new reader |
| D6 | Establish performance baselines | D3, D5 | Run the seeded 10,000-call workload and three-way benchmark. Report CI deltas and propose budgets |
| D7 | Retire the handwritten compiler path | D2, D3, D5 | Pass migration checks, preserve a recovery revision, remove obsolete dependencies and document wire incompatibility |

## E · Distribution readiness carried into 0.2

[Distribution checks](specs/06-distribution.md#acceptance)

| ID | Ticket | Blocked by | Acceptance |
| --- | --- | --- | --- |
| E1 | Verify distribution rights and package names | A1 | Check registry availability, dual license texts, third-party notices and release ownership before any publication |
| E2 | Rehearse clean installation and upgrades | D7, E1 | Dry-run packages, install from artifacts outside the workspace and exercise the support matrix |

## F · 1.0.0 · Stable interoperability

[Roadmap](../ROADMAP.md)

| ID | Ticket | Blocked by | Acceptance |
| --- | --- | --- | --- |
| F1 | Run an external pilot | E2, G9.5 | Record adoption friction, workload measurements and any blockers to API stability |
| F2 | Prove independent upgrades | F1 | Pair old clients with new servers and vice versa. Demonstrate a compatible schema rollout without coordinated deployment |
