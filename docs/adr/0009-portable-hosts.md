# Isolate hosting from dispatch

WebSocket upgrades, write completion and cleanup differ between Node.js, Bun, Deno and Workers. The official Rust client uses Tokio, while generated contracts must remain usable with other adapters.

Keep the [complete-message boundary](0001-independent-rpc-components.md) shared across hosts. Isolate hosting in explicit entry points. Bound all framework-owned queues and honor available host backpressure. Do not promise bounds for buffers the host cannot observe.

A JavaScript deadline ends the right to reply, but cannot terminate an arbitrary promise. Signal cancellation, suppress late outcomes and keep the operation charged against concurrency limits until settlement. This can leave capacity unavailable. Expose diagnostics so operators can identify uncooperative handlers.
