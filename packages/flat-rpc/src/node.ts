import { createServer as httpServer, type IncomingMessage } from "node:http";
import type { Duplex } from "node:stream";
import { WebSocketServer, type WebSocket } from "ws";
import type { createServer } from "./server.js";

type Responder<State> = Pick<ReturnType<typeof createServer<State>>, "connect">;
export type NodeOptions<State> = {
  heartbeatMs?: number;
  perMessageDeflate?: boolean;
  authenticationTimeoutMs?: number;
  maxPendingAuthentications?: number;
  origins: readonly string[];
  allowMissingOrigin: boolean;
} & (undefined extends State ? { authenticate?: Authenticate<State> } : { authenticate: Authenticate<State> });

type Authenticate<State> = (request: IncomingMessage) => State | null | Promise<State | null>;

export function createNodeServer<State>(rpc: Responder<State>, options: NodeOptions<State>) {
  return httpServer((_, response) => response.writeHead(404).end())
    .on("upgrade", createUpgradeHandler(rpc, options));
}

export function createUpgradeHandler<State>(rpc: Responder<State>, options: NodeOptions<State>) {
  const { heartbeatMs, allowMissingOrigin, authenticate, authenticationTimeoutMs = 5000,
    maxPendingAuthentications = 1024 } = options;
  if (!Array.isArray(options.origins) || options.origins.some(value => typeof value !== "string") ||
      typeof allowMissingOrigin !== "boolean") {
    throw new TypeError("explicit origins and allowMissingOrigin required");
  }
  for (const limit of [authenticationTimeoutMs, maxPendingAuthentications]) {
    if (!Number.isInteger(limit) || limit < 1 || limit > 0x7fffffff) throw new RangeError("invalid authentication limit");
  }
  let pending = 0;
  if (heartbeatMs !== undefined && (!Number.isInteger(heartbeatMs) || heartbeatMs < 1 || heartbeatMs > 0x7fffffff)) {
    throw new RangeError("invalid heartbeat interval");
  }
  const origins = new Set(options.origins);
  const host = new WebSocketServer({
    noServer: true, clientTracking: false, maxPayload: 1 << 20,
    perMessageDeflate: options.perMessageDeflate === true,
  });
  return async (request: IncomingMessage, socket: Duplex, head: Buffer) => {
    const destroy = () => socket.destroy();
    socket.on("error", destroy);
    function deny(status: string) {
      socket.end(`HTTP/1.1 ${status}\r\nConnection: close\r\nContent-Length: 0\r\n\r\n`, destroy);
    }
    const origin = request.headers.origin;
    if (origin === undefined ? !allowMissingOrigin : !origins.has(origin)) {
      return deny("403 Forbidden");
    }
    let state: State | null | undefined;
    if (authenticate) {
      if (pending >= maxPendingAuthentications) return deny("503 Service Unavailable");
      pending++;
      let timer: ReturnType<typeof setTimeout>;
      const deadline = new Promise<null>(resolve => {
        timer = setTimeout(() => resolve(null), authenticationTimeoutMs);
      });
      // A timeout ends the handshake. Keep unfinished application work charged.
      const attempt = Promise.resolve().then(() => authenticate(request)).finally(() => { pending--; });
      try {
        state = await Promise.race([attempt, deadline]);
      } catch {
        return deny("401 Unauthorized");
      } finally {
        clearTimeout(timer!);
      }
      if (state === null) return deny("401 Unauthorized");
    }
    try {
      if (socket.destroyed) return;
      socket.off("error", destroy);
      host.handleUpgrade(request, socket, head, ws => {
        startSession(ws, rpc, state as State, heartbeatMs);
      });
    } catch {
      socket.destroy();
    }
  };
}

function startSession<State>(
  ws: WebSocket, rpc: Responder<State>, state: State, heartbeatMs?: number,
) {
  ws.on("error", () => ws.terminate());
  ws.pause();
  ws.binaryType = "arraybuffer";
  // The responder already charges the single in-flight send until its callback.
  let inFlight = 0;
  const session = rpc.connect(() => state, {}, {
    get bufferedAmount() { return Math.max(0, ws.bufferedAmount - inFlight); },
    send(bytes) {
      return new Promise<void>((resolve, reject) => {
        inFlight = bytes.length;
        ws.send(bytes, error => {
          inFlight = 0;
          if (error) reject(error);
          else resolve();
        });
      });
    },
    close: () => ws.terminate(),
  });
  ws.on("close", session.close);
  ws.on("message", (data, binary) => {
    if (!binary || !(data instanceof ArrayBuffer)) return void session.close();
    void session(new Uint8Array(data)).catch(session.close);
  });
  void session.ready.then(() => {
    if (ws.readyState !== ws.OPEN) return;
    ws.resume();
    if (!heartbeatMs) return;
    let waiting = false;
    ws.on("pong", () => { waiting = false; });
    const timer = setInterval(() => {
      if (waiting || ws.readyState !== ws.OPEN) return void session.close();
      waiting = true;
      ws.ping();
    }, heartbeatMs);
    ws.once("close", () => clearInterval(timer));
  }, session.close);
}
