import { createConnection } from "./client.js";
import type { createServer } from "./server.js";

export function connectInMemory<State>(
  server: ReturnType<typeof createServer<State>>,
  ...args: undefined extends State ? [createState?: () => State] : [createState: () => State]
) {
  const dispatch = server.connect(args[0] ?? (() => undefined as State), {}, {
    bufferedAmount: 0,
    send(bytes) { client.receive(bytes); },
    close() { client.disconnected(); },
  });
  const client = createConnection({
    bufferedAmount: 0,
    send(bytes) {
      void dispatch(bytes).catch(client.disconnected);
    },
    close() { void dispatch.close(); },
  });
  return Object.assign(client, { ready: dispatch.ready });
}
