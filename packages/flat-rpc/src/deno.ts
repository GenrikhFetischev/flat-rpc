import { createAuthenticator } from "./authentication.js";
import type { createServer } from "./server.js";

declare const Deno: {
  upgradeWebSocket(request: Request): { socket: WebSocket; response: Response };
};

type Responder<State> = Pick<ReturnType<typeof createServer<State>>, "connect">;
type Authenticate<State> = (request: Request) => State | null | Promise<State | null>;
export type DenoOptions<State> = {
  authenticationTimeoutMs?: number;
  maxPendingAuthentications?: number;
  origins: readonly string[];
  allowMissingOrigin: boolean;
} & (undefined extends State ? { authenticate?: Authenticate<State> } : { authenticate: Authenticate<State> });

export function createUpgradeHandler<State>(rpc: Responder<State>, options: DenoOptions<State>) {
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
      upgrade = Deno.upgradeWebSocket(request);
    } catch {
      return deny(400);
    }
    const { socket, response } = upgrade;
    socket.binaryType = "arraybuffer";
    socket.onopen = () => {
      try {
        const session = rpc.connect(() => result.state, {}, {
          get bufferedAmount() { return socket.bufferedAmount; },
          send(bytes) { socket.send(bytes); },
          close() { socket.close(); },
        });
        socket.onclose = socket.onerror = session.close;
        // Deno cannot pause reads while the connection hook runs.
        let ready = false;
        let early: Uint8Array | undefined;
        void session.ready.then(() => {
          ready = true;
          if (early) void session(early).catch(session.close);
          early = undefined;
        }, session.close);
        socket.onmessage = ({ data }) => {
          if (!(data instanceof ArrayBuffer)) {
            socket.close(4003, "binary messages required");
            return void session.close();
          }
          if (ready) void session(new Uint8Array(data)).catch(session.close);
          else if (early || data.byteLength > (1 << 20)) void session.close();
          else early = new Uint8Array(data);
        };
      } catch {
        socket.close();
      }
    };
    return response;
  };
}
