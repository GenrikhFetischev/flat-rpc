export async function connect(url, { encode, decode }) {
  const socket = new WebSocket(url);
  socket.binaryType = "arraybuffer";
  await new Promise((resolve, reject) => {
    socket.onopen = resolve;
    socket.onerror = reject;
  });
  return {
    echo: (value) =>
      new Promise((resolve, reject) => {
        socket.onclose = () => reject(Error("closed"));
        socket.onmessage = (event) => {
          try {
            resolve(decode(new Uint8Array(event.data)));
          } catch (error) {
            reject(error);
          }
        };
        socket.send(encode(value));
      }),
    close: () => socket.close(),
  };
}
