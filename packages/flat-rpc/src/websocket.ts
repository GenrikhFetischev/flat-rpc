import { createConnection, RpcError, type ConnectionOptions } from "./client.js";

export type SocketState = "connecting" | "open" | "backoff" | "closed";
export type WebSocketOptions = ConnectionOptions & {
  reconnect?: { maxAttempts: number };
  onStateChange?: (state: SocketState) => void;
};

/** Reconnect only after an established connection drops. Never replay calls. */
export async function connectWebSocket(url: string | URL, options: WebSocketOptions = {}) {
  const max = options.reconnect?.maxAttempts ?? 0;
  if (!Number.isSafeInteger(max) || max < 0) throw new RangeError("invalid reconnect limit");
  const endpoint = String(url);
  const observer = options.onStateChange;
  function notify(state: SocketState) {
    // An observer failure must not restart a socket or interrupt cleanup.
    try { observer?.(state); }
    catch (error) { queueMicrotask(() => { throw error; }); }
  }
  let active: ReturnType<typeof createConnection> | undefined;
  let current: WebSocket | undefined;
  let timer: ReturnType<typeof setTimeout> | undefined;
  let stopped = false;
  let attempts = 0;

  function close() {
    if (stopped) return;
    stopped = true;
    clearTimeout(timer);
    active?.disconnected();
    active = undefined;
    current?.close();
    current = undefined;
    notify("closed");
  }

  function schedule() {
    if (attempts >= max) return close();
    const ceiling = Math.min(30000, 250 * 2 ** attempts++);
    const delay = Math.round(ceiling * (1 + Math.random()) / 2);
    timer = setTimeout(() => {
      try { open(); } catch { schedule(); }
    }, delay);
    notify("backoff");
  }

  function open(initial?: { resolve(): void; reject(error: Error): void }) {
    const connection = createConnection({
      get bufferedAmount() { return socket.bufferedAmount; },
      send(bytes) {
        if (socket.readyState !== WebSocket.OPEN) throw new RpcError("Disconnected");
        socket.send(bytes);
      },
      close,
    }, options);
    const socket = new WebSocket(endpoint);
    current = socket;
    socket.binaryType = "arraybuffer";
    socket.onopen = () => {
      if (current !== socket) return;
      active = connection;
      attempts = 0;
      initial?.resolve();
      initial = undefined;
      notify("open");
    };
    socket.onmessage = ({ data }) => {
      if (current !== socket) return;
      if (data instanceof ArrayBuffer) connection.receive(new Uint8Array(data));
      else close();
    };
    socket.onclose = socket.onerror = () => {
      if (current !== socket) return;
      current = undefined;
      active = undefined;
      connection.disconnected();
      socket.close();
      if (initial) {
        initial.reject(new RpcError("Disconnected"));
        close();
      } else {
        schedule();
      }
    };
    notify("connecting");
  }

  await new Promise<void>((resolve, reject) => open({ resolve, reject }));
  const call: ReturnType<typeof createConnection>["call"] = (...args) =>
    active ? active.call(...args) : Promise.reject(new RpcError("Disconnected"));
  return { call, close };
}
