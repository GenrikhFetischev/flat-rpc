type Authenticate<Request, State> = (request: Request) => State | null | Promise<State | null>;

export type AuthenticationOptions<Request, State> = {
  authenticationTimeoutMs?: number;
  maxPendingAuthentications?: number;
  origins: readonly string[];
  allowMissingOrigin: boolean;
} & (undefined extends State
  ? { authenticate?: Authenticate<Request, State> }
  : { authenticate: Authenticate<Request, State> });

export function createAuthenticator<Request, State>(options: AuthenticationOptions<Request, State>) {
  const { allowMissingOrigin, authenticate, authenticationTimeoutMs = 5000,
    maxPendingAuthentications = 1024 } = options;
  if (!Array.isArray(options.origins) || options.origins.some(value => typeof value !== "string") ||
      typeof allowMissingOrigin !== "boolean") {
    throw new TypeError("explicit origins and allowMissingOrigin required");
  }
  for (const limit of [authenticationTimeoutMs, maxPendingAuthentications]) {
    if (!Number.isInteger(limit) || limit < 1 || limit > 0x7fffffff) throw new RangeError("invalid authentication limit");
  }
  let pending = 0;
  const origins = new Set(options.origins);
  return async (request: Request, origin: string | null | undefined) => {
    if (origin == null ? !allowMissingOrigin : !origins.has(origin)) return { status: 403 } as const;
    let state: State | null | undefined;
    if (authenticate) {
      if (pending >= maxPendingAuthentications) return { status: 503 } as const;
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
        return { status: 401 } as const;
      } finally {
        clearTimeout(timer!);
      }
      if (state === null) return { status: 401 } as const;
    }
    return { state: state as State } as const;
  };
}
