import { createAuthenticator, type AuthenticationOptions } from "./authentication.js";
import type { createServer } from "./server.js";

type Socket = WebSocket & { accept(): void };
declare const WebSocketPair: new () => { 0: Socket; 1: Socket };

type Responder<State> = Pick<ReturnType<typeof createServer<State>>, "connect">;
export type WorkersOptions<State> = AuthenticationOptions<Request, State>;

export function createUpgradeHandler<State>(rpc: Responder<State>, options: WorkersOptions<State>) {
  const check = createAuthenticator<Request, State>(options);
  return async (request: Request): Promise<Response> => {
    const deny = (status: number) => new Response(null, { status });
    if (request.method !== "GET" || request.headers.get("upgrade")?.toLowerCase() !== "websocket") {
      return deny(400);
    }
    const result = await check(request, request.headers.get("origin"));
    if (result.status) return deny(result.status);

    const { 0: client, 1: socket } = new WebSocketPair();
    socket.binaryType = "arraybuffer";
    socket.accept();
    let session;
    try {
      session = rpc.connect(() => result.state, {}, {
        get bufferedAmount() { return socket.bufferedAmount ?? 0; },
        send(bytes) { socket.send(bytes); },
        close() { socket.close(); },
      });
    } catch {
      socket.close();
      return deny(503);
    }
    socket.addEventListener("close", session.close);
    socket.addEventListener("error", session.close);
    // WebSocketPair cannot pause reads during the connection hook.
    let ready = false;
    let early: Uint8Array | undefined;
    void session.ready.then(() => {
      ready = true;
      if (early) void session(early).catch(session.close);
      early = undefined;
    }, session.close);
    socket.addEventListener("message", ({ data }) => {
      if (!(data instanceof ArrayBuffer)) return void session.close();
      if (ready) void session(new Uint8Array(data)).catch(session.close);
      else if (early || data.byteLength > (1 << 20)) void session.close();
      else early = new Uint8Array(data);
    });
    const init = { status: 101, webSocket: client };
    return new Response(null, init);
  };
}
