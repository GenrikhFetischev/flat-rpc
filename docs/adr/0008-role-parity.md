# Generate both roles without changing wire v1

The beta binds the Rust implementation to the responder role and the TypeScript implementation to the caller role. That prevents two Rust applications or two JavaScript applications from using the same tooling end to end.

Select generation roles independently per language, keeping the [schema](0002-standard-flatbuffers-contracts.md) and [shared compiler](0007-one-compiler-path.md) unchanged. Preserve existing defaults and test the released beta against the new implementations.

A program can contain both roles. Each connection still has one caller side and one responder side. A request received by a caller remains a protocol error. Independent call ID spaces in [ADR 0003](0003-route-only-requests.md) leave room for a later symmetric design without making old peers accept reverse calls.
