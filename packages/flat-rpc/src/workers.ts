import { createAuthenticator, type AuthenticationOptions } from "./authentication.js";
import { attachSession, type Responder } from "./web-session.js";

type Socket = WebSocket & { accept(): void };
declare const WebSocketPair: new () => { 0: Socket; 1: Socket };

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
    try {
      attachSession(rpc, socket, result.state);
    } catch {
      socket.close();
      return deny(503);
    }
    const init = { status: 101, webSocket: client };
    return new Response(null, init);
  };
}
