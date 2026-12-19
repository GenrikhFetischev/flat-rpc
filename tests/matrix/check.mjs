import { connectWebSocket } from "flat-rpc/websocket";
import { createClient } from "./generated/desk/rpc-client.js";

export async function check(url, key) {
  const connection = await connectWebSocket(url);
  try {
    const api = createClient(connection.call).workspace;
    const entry = { token: "ada-demo", key, text: "café 📝" };
    await api.create({ ...entry, token: "invalid" }).then(
      () => { throw Error("Invalid token accepted"); },
      error => {
        if (error.remoteCode !== 1003 || error.message !== "Sign in") throw error;
      },
    );
    const note = await api.create(entry);
    if (note.key !== key || note.text !== entry.text) throw Error("Incorrect generated reply");
  } finally {
    connection.close();
  }
}
