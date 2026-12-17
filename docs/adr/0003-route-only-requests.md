# Route requests by name and correlate replies by call ID

A readable route avoids coordinating numeric method assignments or requiring a handshake. Only requests carry routes because the caller already knows the expected result type, saving space on replies at the cost of losing a route cross-check. Each caller has its own ID space so both peers can initiate calls independently.
