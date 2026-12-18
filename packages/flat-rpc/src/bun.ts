import type { createServer } from "./server.js";

type Responder<State> = ReturnType<typeof createServer<State>>;
type Data<State> = { state: State };

export type BunOptions<State> = {
  origins: readonly string[];
  allowMissingOrigin: boolean;
  authenticationTimeoutMs?: number;
  maxPendingAuthentications?: number;
  sendPings?: boolean;
  perMessageDeflate?: boolean;
  maxPayloadLength?: number;
} & (undefined extends State ? { authenticate?: Authenticate<State> } : { authenticate: Authenticate<State> });

type Authenticate<State> = (request: Request) => State | null | Promise<State | null>;

export function createBunAdapter<State>(server: Responder<State>, options: BunOptions<State>) {
  const { perMessageDeflate = false, maxPayloadLength = 1 << 20 } = options;
  const { origins, allowMissingOrigin, authenticate, authenticationTimeoutMs = 5000,
    maxPendingAuthentications = 1024 } = options;
  if (!Array.isArray(origins) || typeof allowMissingOrigin !== "boolean") {
    throw new TypeError("explicit origin policy required");
  }
  for (const limit of [authenticationTimeoutMs, maxPendingAuthentications, maxPayloadLength]) {
    if (!Number.isSafeInteger(limit) || limit < 1 || limit > 0x7fffffff) throw new RangeError("invalid limit");
  }
  const drains = new WeakMap<Socket<State>, { bytes: number; resolve(): void }>();
  function release(socket: Socket<State>) {
    drains.get(socket)?.resolve();
    drains.delete(socket);
  }
  let pending = 0;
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
      const origin = request.headers.get("Origin");
      const deny = () => new Response(null, { status: 403 });
      if (origin === null ? !allowMissingOrigin : !origins.includes(origin)) return deny();
      let state: State | undefined;
      if (authenticate) {
        if (pending >= maxPendingAuthentications) return new Response(null, { status: 503 });
        pending++;
        let timer: ReturnType<typeof setTimeout> | undefined;
        try {
          const result = await Promise.race([
            Promise.resolve().then(() => authenticate(request)).finally(() => { pending--; }),
            new Promise<null>(resolve => { timer = setTimeout(() => resolve(null), authenticationTimeoutMs); }),
          ]);
          if (result === null) return deny();
          state = result;
        } catch {
          return deny();
        } finally {
          clearTimeout(timer);
        }
      }
      if (!host.upgrade(request, { data: { state: state as State } })) return new Response(null, { status: 400 });
    },
  };
}

interface Socket<State> {
  data: Data<State>;
  getBufferedAmount?(): number;
  send(bytes: Uint8Array<ArrayBuffer>, compress: boolean): number;
  close(): void;
}
