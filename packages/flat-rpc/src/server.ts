import type { Transport } from "./client.js";
import { Builder } from "flatbuffers";
import { encode, RequestDecoder } from "./wire.js";

export class ApplicationError extends Error {
  constructor(readonly code: number, message: string) {
    super(message);
    if (!Number.isInteger(code) || code < 1000 || code > 65535 ||
        typeof message !== "string" || new TextEncoder().encode(message).length > 4096) {
      throw new RangeError("invalid application error");
    }
  }
}

function failure(id: number, code: number, message: string) {
  const builder = new Builder();
  const text = builder.createString(message);
  builder.startObject(2);
  builder.addFieldOffset(1, text, 0);
  builder.addFieldInt16(0, code, 0);
  builder.finish(builder.endObject());
  return encode({ kind: "error", id, body: builder.asUint8Array() });
}

export interface CallContext<State = unknown> {
  readonly id: number;
  readonly route: string;
  readonly signal: AbortSignal;
  readonly deadline: number;
  readonly connection: unknown;
  readonly state: State;
}

interface Method {
  route: string;
  decode(bytes: Uint8Array): unknown;
  encode(value: never): Uint8Array;
}

type Methods = Record<string, Method>;
type Handlers<M extends Methods, State> = {
  [K in keyof M]: (
    request: ReturnType<M[K]["decode"]>, context: CallContext<State>
  ) => Parameters<M[K]["encode"]>[0] | Promise<Parameters<M[K]["encode"]>[0]>;
};

export type Middleware<State = unknown> =
  (context: CallContext<State>, next: () => Promise<void>) => Promise<void>;

type Layers<State> = { middleware?: readonly Middleware<State>[] };

const invalidRequest = Symbol();

type Dispatch<State> = (bytes: Uint8Array, context: CallContext<State>) => Promise<() => Uint8Array>;

function methodDispatcher<M extends Method, State>(
  method: M,
  invoke: (request: ReturnType<M["decode"]>, context: CallContext<State>) => unknown,
  serverLayers: readonly Middleware<State>[],
  methodLayers: readonly Middleware<State>[],
): Dispatch<State> {
  return async (bytes, context) => {
    const layers = [...serverLayers, ...methodLayers];
    let result: unknown;
    async function run(index: number): Promise<void> {
      if (index === layers.length) {
        let request;
        try {
          request = method.decode(bytes) as ReturnType<M["decode"]>;
        } catch {
          throw invalidRequest;
        }
        result = await invoke(request, context);
      } else {
        let downstream: Promise<void> | undefined;
        let done = false;
        try {
          await layers[index](context, () => {
            if (done || downstream || context.signal.aborted) throw new Error("invalid next");
            downstream = run(index + 1);
            // Middleware can drop the promise or throw before awaiting it.
            void downstream.catch(() => {});
            return downstream;
          });
        } catch (error) {
          done = true;
          await downstream?.catch(() => {});
          throw error;
        }
        done = true;
        if (downstream) await downstream;
      }
    }
    await run(0);
    return () => {
      if (result instanceof Error || Object.prototype.toString.call(result) === "[object Error]") {
        throw new TypeError("handler returned an Error");
      }
      return method.encode(result as never);
    };
  };
}

type Hook = (connection: unknown, signal: AbortSignal) => void | Promise<void>;
export interface ServerOptions {
  maxFrameBytes?: number;
  maxBufferedBytes?: number;
  onConnect?: Hook;
  onDisconnect?: Hook;
  hookTimeoutMs?: number;
  timeoutMs?: number;
  maxPendingEvents?: number;
  onCallEvent?: (event: { id: number; route: string; phase: Phase }) => void;
  maxConnections?: number;
  maxActiveCalls?: number;
  maxHandlers?: number;
}

function limit(value: number, max = Number.MAX_SAFE_INTEGER) {
  if (!Number.isSafeInteger(value) || value < 1 || value > max) throw new RangeError("invalid server limit");
  return value;
}

type Phase = "completed" | "failed" | "rejected" | "timedOut" | "lateSettlement";
type Route<State> = { timeoutMs: number; dispatch: Dispatch<State>; active: number; cap: number };

export function createServer<State = undefined>(config: ServerOptions = {}) {
  const { maxConnections = 1024, maxActiveCalls = 4096, maxHandlers = 64 } = config;
  for (const n of [maxConnections, maxActiveCalls, maxHandlers]) limit(n);
  const timeoutMs = limit(config.timeoutMs ?? 30000, 0x7fffffff);
  const hookTimeout = limit(config.hookTimeoutMs ?? 5000, 0x7fffffff);
  const frameLimit = limit(config.maxFrameBytes ?? 1 << 20);
  const bufferLimit = limit(config.maxBufferedBytes ?? 4 << 20);
  const maxPendingEvents = limit(config.maxPendingEvents ?? 1024);
  let pendingEvents = 0;
  const counts = { droppedEvents: 0, connections: 0, activeCalls: 0, completed: 0, failed: 0, rejected: 0, timedOut: 0, bufferedBytes: 0 };
  const sessions = new Set<(graceMs: number) => Promise<void>>();
  let stopping = false;
  const routes = new Map<string, Route<State>>();
  const services = new Set<string>();
  const middleware: Middleware<State>[] = [];
  return {
    async shutdown(graceMs = 0) {
      if (graceMs !== 0) limit(graceMs, 0x7fffffff);
      stopping = true;
      await Promise.all([...sessions].map(drain => drain(graceMs)));
    },
    stats: () => ({ ...counts }),
    use(layer: Middleware<State>) {
      middleware.push(layer);
      return this;
    },
    register<M extends Methods>(
      service: { name: string; methods: M },
      handlers: Handlers<NoInfer<M>, State>,
      options: Layers<State> & { methods?: Partial<Record<keyof M, Layers<State> & { maxHandlers?: number; timeoutMs?: number }>> } = {},
    ) {
      if (services.has(service.name)) throw new Error("duplicate service " + service.name);
      const pending = new Map<string, Route<State>>();
      for (const key in service.methods) {
        const method = service.methods[key];
        if (routes.has(method.route) || pending.has(method.route)) {
          throw new Error("duplicate route " + method.route);
        }
        if (typeof handlers[key] !== "function") throw new TypeError("missing handler " + key);
        const cap = limit(options.methods?.[key]?.maxHandlers ?? maxActiveCalls, maxActiveCalls);
        pending.set(method.route, { active: 0, cap,
          timeoutMs: limit(options.methods?.[key]?.timeoutMs ?? timeoutMs, timeoutMs),
          dispatch: methodDispatcher(
            method,
            (request, context) => handlers[key](request, context),
            middleware,
            [...options.middleware ?? [], ...options.methods?.[key]?.middleware ?? []],
          ),
        });
      }
      services.add(service.name);
      for (const [route, dispatch] of pending) routes.set(route, dispatch);
      return this;
    },
    connect(createState: () => State, connection: unknown = {}, transport?: Transport) {
      if (stopping) throw new Error("server stopping");
      if (sessions.size >= maxConnections) throw new Error("connection limit");
      counts.connections++;
      const cancellations = new Set<() => void>();
      let initialized = !config.onConnect;
      let closed = false;
      let pending = 0;
      let active = 0;
      let finish!: () => void;
      const cleanup = new Promise<void>(resolve => { finish = resolve; });
      function drained() {
        if (stopping && !pending && !active) void close();
      }
      function drain(graceMs: number) {
        if (!graceMs) return close();
        drained();
        const timer = setTimeout(close, graceMs);
        return cleanup.finally(() => clearTimeout(timer));
      }
      sessions.add(drain);
      const opening = new AbortController();
      async function hook(fn: Hook, controller: AbortController) {
        const { signal } = controller;
        const cancelled = new Promise<never>((_, reject) => {
          signal.addEventListener("abort", () => reject(new Error("hook cancelled")), { once: true });
        });
        const timer = setTimeout(() => controller.abort(), hookTimeout);
        try {
          await Promise.race([cancelled, fn(connection, signal)]);
        } finally {
          clearTimeout(timer);
        }
      }
      type Write = { bytes: Uint8Array<ArrayBuffer>; resolve(): void; reject(reason: unknown): void };
      const writes: Write[] = [];
      let buffered = 0;
      async function flush(writer: Transport) {
        while (writes.length) {
          const write = writes[0];
          try {
            await writer.send(write.bytes);
          } catch {
            void close();
            return;
          }
          if (closed) return;
          writes.shift();
          buffered -= write.bytes.length;
          counts.bufferedBytes -= write.bytes.length;
          write.resolve();
        }
      }
      function close() {
        if (closed) return cleanup;
        closed = true;
        counts.connections--;
        counts.bufferedBytes -= buffered;
        buffered = 0;
        for (const write of writes.splice(0)) write.reject(new Error("closed"));
        try { transport?.close(); } catch { /* still release calls */ }
        if (!initialized) opening.abort();
        for (const cancel of cancellations) cancel();
        if (initialized && config.onDisconnect) {
          void hook(config.onDisconnect, new AbortController()).then(finish, finish);
          void cleanup.then(() => sessions.delete(drain));
        } else {
          sessions.delete(drain);
          finish();
        }
        return cleanup;
      }
      const ready = config.onConnect ? hook(config.onConnect, opening).then(() => {
        if (closed) throw new Error("closed");
        initialized = true;
      }) : Promise.resolve();
      void ready.catch(close);
      const decoder = new RequestDecoder();
      const handle = ({ id, route, body }: ReturnType<RequestDecoder["decode"]>) => {
        if (closed) throw new Error("closed");
        if (!initialized) throw new Error("initializing");

        function report(phase: Phase) {
          if (phase !== "lateSettlement") counts[phase]++;
          if (!config.onCallEvent) return;
          if (pendingEvents >= maxPendingEvents) {
            counts.droppedEvents++;
            return;
          }
          pendingEvents++;
          queueMicrotask(async () => {
            try { await config.onCallEvent?.({ phase, id, route }); } catch { /* isolated */ }
            finally { pendingEvents--; }
          });
        }
        const method = routes.get(route);
        if (stopping || !method || active >= maxHandlers || counts.activeCalls >= maxActiveCalls || method.active >= method.cap) {
          report("rejected");
          return { bytes: method ? failure(id, 4, "Overloaded") : failure(id, 1, "UnknownMethod"), report: undefined };
        }
        active++;
        method.active++;
        counts.activeCalls++;
        const controller = new AbortController();
        const deadline = Date.now() + method.timeoutMs;
        return new Promise<{ bytes: Uint8Array<ArrayBuffer>; report?: (fallback: boolean) => void }>((resolve, reject) => {
          function cancel() {
            clearTimeout(timer);
            controller.abort();
            reject(new Error("closed"));
          }
          cancellations.add(cancel);
          function expire() {
            cancellations.delete(cancel);
            report("timedOut");
            controller.abort();
            resolve({ bytes: failure(id, 5, "Internal") });
          }
          const timer = setTimeout(expire, method.timeoutMs);
          let completed = false;
          async function execute(dispatch: Dispatch<State>) {
            try {
              const context = Object.freeze({ id, route, signal: controller.signal,
                deadline, connection, state: createState() });
              let serialize;
              try {
                serialize = await dispatch(body, context);
              } catch (error) {
                if (error === invalidRequest) return failure(id, 2, "InvalidRequest");
                if (error instanceof ApplicationError) {
                  const { code, message } = new ApplicationError(error.code, error.message);
                  return failure(id, code, message);
                }
                throw error;
              }
              if (!controller.signal.aborted && Date.now() < deadline) {
                const bytes = encode({ kind: "success", id, body: serialize() }, frameLimit);
                completed = true;
                return bytes;
              }
            } catch { /* never expose internal errors */ }
            return failure(id, 5, "Internal");
          }
          void execute(method.dispatch).then(reply => {
            clearTimeout(timer);
            cancellations.delete(cancel);
            active--;
            method.active--;
            counts.activeCalls--;
            drained();
            if (controller.signal.aborted) return report("lateSettlement");
            if (Date.now() >= deadline) return expire();
            resolve({ bytes: reply, report: fallback => report(completed && !fallback ? "completed" : "failed") });
          });
        });
      };
      async function receive(bytes: Uint8Array) {
        if (!initialized) throw new Error("initializing");
        pending++;
        try {
          const request = decoder.decode(bytes, frameLimit);
          const outcome = handle(request);
          const result = outcome instanceof Promise ? await outcome : outcome;
          let reply = result.bytes;
          if (closed) throw new Error("closed");
          const available = bufferLimit - buffered - (transport?.bufferedAmount ?? 0);
          const fallback = reply.length > Math.min(available, frameLimit);
          result.report?.(fallback);
          if (fallback) {
            reply = failure(request.id, 5, "Internal");
            if (reply.length > Math.min(available, frameLimit)) throw new Error("reply capacity");
          }
          if (transport) {
            const writer = transport;
            await new Promise<void>((resolve, reject) => {
              buffered += reply.length;
              counts.bufferedBytes += reply.length;
              writes.push({ bytes: reply, resolve, reject });
              if (writes.length === 1) void flush(writer);
            });
          }
          return reply;
        } catch (error) {
          void close();
          throw error;
        } finally {
          pending--;
          drained();
        }
      }
      return Object.assign(receive, { ready, close });
    },
  };
}
