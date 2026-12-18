import type { createServer } from "./server.js";

export type Responder<State> = Pick<ReturnType<typeof createServer<State>>, "connect">;

/** Attach a WebSocket that is already open and has arraybuffer binaryType. */
export function attachSession<State>(rpc: Responder<State>, socket: WebSocket, state: State) {
  const session = rpc.connect(() => state, {}, {
    get bufferedAmount() { return socket.bufferedAmount ?? 0; },
    send(bytes) { socket.send(bytes); },
    close() { socket.close(); },
  });
  socket.addEventListener("close", session.close);
  socket.addEventListener("error", session.close);
  // Neither host can pause reads during the connection hook.
  let ready = false;
  let early: Uint8Array | undefined;
  void session.ready.then(() => {
    ready = true;
    if (early) void session(early).catch(session.close);
    early = undefined;
  }, session.close);
  socket.addEventListener("message", ({ data }) => {
    if (!(data instanceof ArrayBuffer)) {
      socket.close(4003, "binary messages required");
      return void session.close();
    }
    if (ready) void session(new Uint8Array(data)).catch(session.close);
    else if (early || data.byteLength > (1 << 20)) void session.close();
    else early = new Uint8Array(data);
  });
}
