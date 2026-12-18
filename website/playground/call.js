import { createConnection } from "flat-rpc";
import { ApplicationError, createServer } from "flat-rpc/server";
import { createClient, NotesService } from "./generated/rpc.js";

export async function call(method, request, outcome) {
  const server = createServer().register(NotesService, {
    get({ key }) {
      return { key, text: key === "welcome" ? "Hello from flat-rpc!" : null };
    },
    exists({ key }) {
      return { exists: key === "welcome" };
    },
  });
  server.use(async (_, next) => {
    if (outcome === "Application error")
      throw new ApplicationError(1001, "Access denied");
    if (outcome === "Timeout")
      await new Promise((resolve) => setTimeout(resolve, 500));
    await next();
  });
  const frames = [];
  const dispatch = server.connect(
    () => undefined,
    {},
    {
      bufferedAmount: 0,
      send(bytes) {
        frames.push(bytes);
        connection.receive(bytes);
      },
      close() {
        connection.disconnected();
      },
    },
  );
  const connection = createConnection({
    bufferedAmount: 0,
    send(bytes) {
      frames.push(bytes);
      void dispatch(bytes).catch(connection.disconnected);
    },
    close() {
      void dispatch.close();
    },
  });
  try {
    await dispatch.ready;
    const result = await createClient(connection.call).notes[method](request, {
      timeoutMs: outcome === "Timeout" ? 100 : 10000,
    });
    return { result, frames };
  } catch (error) {
    return { error, frames };
  } finally {
    connection.close();
  }
}
