import { createAuthenticator, type AuthenticationOptions } from "./authentication.js";
import { attachSession, type Responder } from "./web-session.js";

declare const Deno: {
  upgradeWebSocket(request: Request, options: { idleTimeout: number }): { socket: WebSocket; response: Response };
};

export type DenoOptions<State> = AuthenticationOptions<Request, State> & {
  /** Native WebSocket idle timeout in seconds. Zero disables it. */
  idleTimeout?: number;
};

export function createUpgradeHandler<State>(rpc: Responder<State>, options: DenoOptions<State>) {
  const { idleTimeout = 30 } = options;
  if (!Number.isInteger(idleTimeout) || idleTimeout < 0 || idleTimeout > 0x7fffffff) {
    throw new RangeError("invalid idle timeout");
  }
  const check = createAuthenticator<Request, State>(options);
  return async (request: Request): Promise<Response> => {
    const deny = (status: number) => new Response(null, { status });
    if (request.method !== "GET" || request.headers.get("upgrade")?.toLowerCase() !== "websocket") {
      return deny(400);
    }
    const result = await check(request, request.headers.get("origin"));
    if (result.status) return deny(result.status);
    let upgrade;
    try {
      upgrade = Deno.upgradeWebSocket(request, { idleTimeout });
    } catch {
      return deny(400);
    }
    const { socket, response } = upgrade;
    socket.binaryType = "arraybuffer";
    socket.onopen = () => {
      try {
        attachSession(rpc, socket, result.state);
      } catch {
        socket.close();
      }
    };
    return response;
  };
}
