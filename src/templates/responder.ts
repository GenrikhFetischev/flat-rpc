import { createServer } from "flat-rpc/server";
import { createNodeServer } from "flat-rpc/node";
import { EchoService } from "./bindings/rpc.js";

const server = createServer().register(EchoService, { say: request => request });
const host = createNodeServer(server, { origins: [], allowMissingOrigin: true });
host.listen(0, "127.0.0.1", () => {
  const address = host.address();
  if (address && typeof address !== "string") console.log("ws://127.0.0.1:" + address.port);
});
