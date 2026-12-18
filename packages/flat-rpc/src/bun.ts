import { createAuthenticator, type AuthenticationOptions } from "./authentication.js";
import type { createServer } from "./server.js";

type Responder<State> = ReturnType<typeof createServer<State>>;
type Data<State> = { state: State };

export type BunOptions<State> = AuthenticationOptions<Request, State> & {
  sendPings?: boolean;
  perMessageDeflate?: boolean;
  maxPayloadLength?: number;
};

export function createBunAdapter<State>(server: Responder<State>, options: BunOptions<State>) {
  const { perMessageDeflate = false, maxPayloadLength = 1 << 20 } = options;
  const check = createAuthenticator<Request, State>(options);
  if (!Number.isSafeInteger(maxPayloadLength) || maxPayloadLength < 1 || maxPayloadLength > 0x7fffffff) {
    throw new RangeError("invalid payload limit");
  }
  const drains = new WeakMap<Socket<State>, { bytes: number; resolve(): void }>();
  function release(socket: Socket<State>) {
    drains.get(socket)?.resolve();
    drains.delete(socket);
  }
  const opening = new WeakMap<Socket<State>, { first?: Uint8Array }>();
  const sessions = new WeakMap<Socket<State>, ReturnType<Responder<State>["connect"]>>();
  return {
    websocket: {
      perMessageDeflate,
      maxPayloadLength,
      sendPings: options.sendPings ?? true,
      drain: release,
      open(socket: Socket<State>) {
        try {
          const session = server.connect(() => socket.data.state, socket, {
            get bufferedAmount() {
              // The responder charges the entire pending write until drain.
              const charged = drains.get(socket)?.bytes ?? 0;
              return Math.max(0, (socket.getBufferedAmount?.() ?? 0) - charged);
            },
            send(bytes) {
              const result = socket.send(bytes, perMessageDeflate);
              // Bun has already enqueued the frame on -1.
              if (result === -1) return new Promise<void>(resolve => drains.set(socket, { bytes: bytes.length, resolve }));
              if (result === 0) throw new Error("dropped write");
            },
            close() {
              opening.delete(socket);
              release(socket);
              if (sessions.delete(socket)) socket.close();
            },
          });
          sessions.set(socket, session);
          const waiting: { first?: Uint8Array } = {};
          opening.set(socket, waiting);
          void session.ready.then(() => {
            if (opening.delete(socket) && waiting.first) {
              void session(waiting.first).catch(() => session.close());
            }
          }, () => session.close());
        } catch {
          socket.close();
        }
      },
      message(socket: Socket<State>, message: Uint8Array | ArrayBuffer | string) {
        const session = sessions.get(socket);
        if (!session) return;
        if (typeof message === "string" || message.byteLength > maxPayloadLength) {
          void session.close();
          return;
        }
        const bytes = message instanceof ArrayBuffer ? new Uint8Array(message) : message;
        const waiting = opening.get(socket);
        if (waiting) {
          if (waiting.first) void session.close();
          else waiting.first = new Uint8Array(bytes);
          return;
        }
        void session(bytes)
          .catch(() => session.close());
      },
      close(socket: Socket<State>) {
        const session = sessions.get(socket);
        sessions.delete(socket);
        void session?.close();
      },
    },
    async fetch(request: Request, host: { upgrade(request: Request, options: { data: Data<State> }): boolean }) {
      const result = await check(request, request.headers.get("Origin"));
      if (result.status) return new Response(null, { status: result.status === 401 ? 403 : result.status });
      if (!host.upgrade(request, { data: { state: result.state } })) return new Response(null, { status: 400 });
    },
  };
}

interface Socket<State> {
  data: Data<State>;
  getBufferedAmount?(): number;
  send(bytes: Uint8Array<ArrayBuffer>, compress: boolean): number;
  close(): void;
}
