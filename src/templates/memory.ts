import { createServer } from "flat-rpc/server";
import { connectInMemory } from "flat-rpc/testing";
import { EchoService, createClient } from "./bindings/rpc.js";

const server = createServer().register(EchoService, { say: request => request });
const connection = connectInMemory(server);
try {
  const reply = await createClient(connection.call).echo.say({ text: "hello" });
  if (reply.text !== "hello") throw Error("Unexpected reply");
  console.log(reply.text);
} finally {
  connection.close();
}
