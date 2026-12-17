# Keep the RPC contract independent of transport and language

Ship a compiler, runtime libraries and an official WebSocket adapter so developers can make calls without writing transport glue. Keep the protocol language-independent and the adapter replaceable so another transport can reuse generated services. Model caller and responder per call so future server-initiated calls and events can share a connection with browser-initiated calls.
