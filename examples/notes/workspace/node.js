import { createServer, ApplicationError } from "flat-rpc/server";
import { createNodeServer } from "flat-rpc/node";
import { WorkspaceService } from "../generated/desk/rpc-server.js";
import { once } from "node:events";

function user(token) {
  if (token === "ada-demo") return "Ada";
  if (token === "leo-demo") return "Leo";
  throw new ApplicationError(1003, "Sign in");
}
export async function listen(origin) {
  const notes = new Map();
  const apply =
    (action) =>
    ({ token, key, text }) => {
      const owner = user(token);
      if (
        !key ||
        /[\r\n]/.test(key) ||
        Buffer.byteLength(key) > 100 ||
        Buffer.byteLength(text) > 4096
      )
        throw new ApplicationError(
          1004,
          "Use a single-line title up to 100 bytes and text up to 4096 bytes",
        );
      const old = notes.get(key);
      if (old) {
        if (owner !== old.owner)
          throw new ApplicationError(1002, "Private note");
        if (action === "create")
          throw new ApplicationError(1001, "Title already exists");
        if (action === "delete") notes.delete(key);
        if (action !== "update") return old.note;
      } else if (action !== "create")
        throw new ApplicationError(1000, "Note missing");
      if (!old && notes.size >= 100)
        throw new ApplicationError(1005, "Workspace full");
      const note = { key, text };
      notes.set(key, { owner, note });
      return note;
    };
  const rpc = createServer().register(WorkspaceService, {
    create: apply("create"),
    get: apply("get"),
    update: apply("update"),
    delete: apply("delete"),
    search({ token, term }) {
      const who = user(token);
      return {
        notes: [...notes.values()]
          .filter(({ owner }) => owner === who)
          .map(({ note }) => note)
          .filter((n) => n.key.includes(term) || n.text.includes(term))
          .sort((a, b) =>
            Buffer.compare(Buffer.from(a.key), Buffer.from(b.key)),
          ),
      };
    },
  });
  const host = createNodeServer(rpc, {
    origins: [origin],
    allowMissingOrigin: true,
  });
  host.listen(0, "127.0.0.1");
  await once(host, "listening");
  return host.address().port;
}
