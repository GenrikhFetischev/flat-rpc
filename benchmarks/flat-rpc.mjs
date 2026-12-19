import { createClient } from "./generated/rpc-client.ts";
import { connectWebSocket } from "flat-rpc/websocket";

export async function connect(url) {
  const { call, close } = await connectWebSocket(url);
  return { echo: createClient(call).echo.roundTrip, close };
}
