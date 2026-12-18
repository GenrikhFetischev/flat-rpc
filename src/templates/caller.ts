import { connectWebSocket } from "flat-rpc/websocket";
import { createClient } from "./bindings/rpc.js";

const connection = await connectWebSocket(process.argv[2]);
