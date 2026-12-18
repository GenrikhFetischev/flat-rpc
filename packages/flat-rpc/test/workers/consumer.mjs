import { RpcError, createConnection } from "flat-rpc";
import { connectWebSocket } from "flat-rpc/websocket";
import { encode, decode } from "flat-rpc/wire";
import { verifyResponse, verifyRequest } from "flat-rpc/verify";
import { createServer } from "flat-rpc/server";
import { connectInMemory } from "flat-rpc/testing";

export async function check(...adapters) {
  for (const fn of [...adapters, createConnection, connectWebSocket, encode, decode, verifyResponse, verifyRequest]) {
    if (typeof fn !== "function") throw Error("Missing runtime export");
  }
  // An unknown route makes the responder encode a FlatBuffers error for the caller.
  const caller = connectInMemory(createServer());
  try {
    await caller.call("Missing.method", new Uint8Array());
  } catch (error) {
    if (error instanceof RpcError && error.code === "UnknownMethod") return;
    throw error;
  }
  throw Error("Expected UnknownMethod");
}
