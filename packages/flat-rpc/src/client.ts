import { verifyError } from "./error-body.js";
import { decode, encode } from "./wire.js";

/** One connection. Deliver complete binary views via receive and signal loss via disconnected. */
export interface Transport {
  /** Accept one complete frame in order. Throw or reject on write failure. */
  send(bytes: Uint8Array<ArrayBuffer>): void | Promise<void>;
  close(): void;
  /** Bytes queued by the host for transmission. */
  readonly bufferedAmount: number;
}

export type CallOptions = { signal?: AbortSignal; timeoutMs?: number };
export type CallEvent =
  | { phase: "request" | "response"; id: number }
  | { phase: "error"; id: number; code: Code };

export type ConnectionOptions = {
  onCallEvent?: (event: CallEvent) => void;
  timeoutMs?: number;
  firstId?: number;
  maxPending?: number;
  maxBufferedBytes?: number;
  maxFrameBytes?: number;
};

const remoteCodes = new Map<number, Code>([
  [1, "UnknownMethod"], [2, "InvalidRequest"], [4, "Overloaded"], [5, "Internal"],
] as const);

type Code = "Disconnected" | "Protocol" | "IdExhausted" | "Capacity" | "Aborted"
  | "Timeout" | "InvalidTimeout" | "InvalidRequest" | "InvalidResponse" | "Application"
  | "UnknownMethod" | "Overloaded" | "Internal" | "RemoteUnknown";

export class RpcError extends Error {
  readonly name = "RpcError";
  readonly remoteCode?: number;
  readonly details?: Uint8Array;
  readonly retryAfterMs?: number;

  constructor(readonly code: Code, readonly outcomeUnknown = false,
              remote?: ReturnType<typeof verifyError>) {
    super(remote?.message ?? code);
    this.remoteCode = remote?.code;
    this.details = remote?.details;
    this.retryAfterMs = remote?.retryAfterMs;
  }
}

function remoteError(body: Uint8Array) {
  const remote = verifyError(body);
  const code = remote.code >= 1000 ? "Application" : remoteCodes.get(remote.code) ?? "RemoteUnknown";
  return new RpcError(code, false, remote);
}

export function createConnection(transport: Transport, options: ConnectionOptions = {}) {
  const { maxPending = 64, maxBufferedBytes = 4 << 20, maxFrameBytes = 1 << 20 } = options;
  for (const limit of [maxPending, maxBufferedBytes, maxFrameBytes]) {
    if (!Number.isSafeInteger(limit) || limit < 1) throw new RangeError("invalid connection limit");
  }
  const first = options.firstId ?? 1;
  if (!Number.isInteger(first) || first < 1 || first > 0xffffffff) throw new RangeError("invalid first ID");
  const observer = options.onCallEvent;
  // Defer notifications so observers cannot interrupt send or cleanup.
  function notify(event: CallEvent) {
    queueMicrotask(async () => {
      try { await observer?.(event); } catch { /* Observation is best effort. */ }
    });
  }
  let next = first;
  let closed = false;
  const pending = new Map<number, (result: Uint8Array | RpcError) => void>();

  function terminate(code: "Protocol" | "Disconnected", closeTransport: boolean) {
    if (closed) return;
    closed = true;
    for (const settle of pending.values()) settle(new RpcError(code, true));
    if (closeTransport) transport.close();
  }

  function call(route: string, body: Uint8Array, { signal, timeoutMs = options.timeoutMs ?? 10000 }: CallOptions = {}) {
    return new Promise<Uint8Array>((resolve, reject) => {
      if (closed) throw new RpcError("Disconnected");
      if (next > 0xffffffff) throw new RpcError("IdExhausted");
      if (signal?.aborted) throw new RpcError("Aborted");
      if (!Number.isInteger(timeoutMs) || timeoutMs < 1 || timeoutMs > 0x7fffffff) {
        throw new RpcError("InvalidTimeout");
      }
      if (pending.size >= maxPending) throw new RpcError("Capacity");
      const id = next;
      let bytes: Uint8Array<ArrayBuffer>;
      try {
        bytes = encode({ kind: "request", route, id, body }, maxFrameBytes);
      } catch {
        throw new RpcError("InvalidRequest");
      }
      if (transport.bufferedAmount + bytes.length > maxBufferedBytes) throw new RpcError("Capacity");
      next++;
      const abort = () => finish(new RpcError("Aborted", true));
      const timer = setTimeout(() => finish(new RpcError("Timeout", true)), timeoutMs);
      function finish(result: Uint8Array | RpcError) {
        if (!pending.delete(id)) return;
        clearTimeout(timer);
        signal?.removeEventListener("abort", abort);
        if (observer) notify(result instanceof RpcError
          ? { phase: "error", id, code: result.code }
          : { phase: "response", id });
        if (result instanceof RpcError) reject(result);
        else resolve(result);
        if (!pending.size && next > 0xffffffff) terminate("Disconnected", true);
      }
      pending.set(id, finish);
      if (observer) notify({ phase: "request", id });
      signal?.addEventListener("abort", abort, { once: true });
      const failed = () => finish(new RpcError("Disconnected", true));
      try {
        transport.send(bytes)?.catch(failed);
      } catch {
        failed();
      }
    });
  }

  function receive(bytes: Uint8Array) {
    if (closed) return;
    let frame;
    try {
      frame = decode(bytes, maxFrameBytes);
    } catch {
      return terminate("Protocol", true);
    }
    if (frame.kind === "request" || frame.id < first || frame.id >= next) {
      return terminate("Protocol", true);
    }
    pending.get(frame.id)?.(frame.kind === "error" ? remoteError(frame.body) : frame.body);
  }

  return {
    call, receive,
    get pendingCount() { return pending.size; },
    disconnected: () => terminate("Disconnected", false),
    close: () => terminate("Disconnected", true),
  };
}
