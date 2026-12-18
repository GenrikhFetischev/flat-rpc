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
    let last = -1;
    let result: unknown;
    async function run(index: number): Promise<void> {
      if (index <= last) throw new Error("next called twice");
      last = index;
      if (index === layers.length) {
        let request;
        try {
          request = method.decode(bytes) as ReturnType<M["decode"]>;
        } catch {
          throw invalidRequest;
        }
        result = await invoke(request, context);
      } else {
        await layers[index](context, () => run(index + 1));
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

export function createServer<State = undefined>() {
  const routes = new Map<string, Dispatch<State>>();
  const services = new Set<string>();
  const middleware: Middleware<State>[] = [];
  return {
    use(layer: Middleware<State>) {
      middleware.push(layer);
      return this;
    },
    register<M extends Methods>(
      service: { name: string; methods: M },
      handlers: Handlers<NoInfer<M>, State>,
      options: Layers<State> & { methods?: Partial<Record<keyof M, Layers<State>>> } = {},
    ) {
      if (services.has(service.name)) throw new Error("duplicate service " + service.name);
      const pending = new Map<string, Dispatch<State>>();
      for (const key in service.methods) {
        const method = service.methods[key];
        if (routes.has(method.route) || pending.has(method.route)) {
          throw new Error("duplicate route " + method.route);
        }
        if (typeof handlers[key] !== "function") throw new TypeError("missing handler " + key);
        pending.set(method.route, methodDispatcher(
          method,
          (request, context) => handlers[key](request, context),
          middleware,
          [...options.middleware ?? [], ...options.methods?.[key]?.middleware ?? []],
        ));
      }
      services.add(service.name);
      for (const [route, dispatch] of pending) routes.set(route, dispatch);
      return this;
    },
    connect(createState: () => State, connection: unknown = {}) {
      const decoder = new RequestDecoder();
      return async (bytes: Uint8Array) => {
        const { id, route, body } = decoder.decode(bytes);
        const dispatch = routes.get(route);
        if (!dispatch) return failure(id, 1, "UnknownMethod");
        try {
          const context = Object.freeze({ id, route, signal: new AbortController().signal,
            deadline: Infinity, connection, state: createState() });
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
          return encode({ kind: "success", id, body: serialize() });
        } catch {
          return failure(id, 5, "Internal");
        }
      };
    },
  };
}
