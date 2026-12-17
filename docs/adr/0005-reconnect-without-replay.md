# Reconnect without replaying calls

A responder may commit a write just before the connection drops, leaving the caller uncertain whether it succeeded. The WebSocket adapter can reconnect when explicitly configured, but the runtime never retries calls or queues them while disconnected. Applications decide whether repeating an operation is safe.
