import { createConnection, RpcError, type ConnectionOptions } from "./client.js";

/** One binary socket per connection. Calls are never queued before open. */
export async function connectWebSocket(url: string | URL, options: ConnectionOptions = {}) {
  let socket: WebSocket;
  const connection = createConnection({
    get bufferedAmount() { return socket.bufferedAmount; },
    send(bytes) {
      if (socket.readyState !== WebSocket.OPEN) throw new RpcError("Disconnected");
      socket.send(bytes);
    },
    close() { socket.close(); },
  }, options);

  socket = new WebSocket(url);
  socket.binaryType = "arraybuffer";
  await new Promise<void>((resolve, reject) => {
    socket.onopen = () => resolve();
    socket.onmessage = ({ data }) => {
      if (data instanceof ArrayBuffer) connection.receive(new Uint8Array(data));
      else connection.close();
    };
    socket.onclose = socket.onerror = () => {
      connection.disconnected();
      reject(new RpcError("Disconnected"));
    };
  });
  return { call: connection.call, close: connection.close };
}
