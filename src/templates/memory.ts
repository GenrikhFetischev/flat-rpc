import { createServer } from "flat-rpc/server";
import { connectInMemory } from "flat-rpc/testing";
import { EchoService, createClient } from "./bindings/rpc.js";

const server = createServer().register(EchoService, { say: request => request });
const connection = connectInMemory(server);
