import { createConnection } from "./client.js";
import type { createServer } from "./server.js";

export function connectInMemory<State>(
  server: ReturnType<typeof createServer<State>>,
  ...args: undefined extends State ? [createState?: () => State] : [createState: () => State]
) {
  const dispatch = server.connect(args[0] ?? (() => undefined as State));
  const client = createConnection({
    bufferedAmount: 0,
    send(bytes) {
      void dispatch(bytes).then(client.receive, client.disconnected);
    },
    close() {},
  });
  return client;
}
