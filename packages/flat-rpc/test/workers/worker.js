import { createUpgradeHandler } from "flat-rpc/workers";
import { createServer } from "flat-rpc/server";

function handler(options, size = 1) {
  const rpc = createServer(options).register({
    name: "S", methods: { a: { route: "S.a", decode: x => x, encode: x => x } },
  }, { a: (_, ctx) => new Uint8Array(size).fill(ctx.state) });
  return createUpgradeHandler(rpc, {
    origins: ["https://example.org"], allowMissingOrigin: false,
    authenticate: async request => request.headers.has("authorization") ? 42 : null,
  });
}

export class Room {
  fetch = handler();
}

const upgrade = handler();
const limited = handler({ maxBufferedBytes: 1024 }, 1024);
const delayed = handler({ onConnect: () => new Promise(resolve => setTimeout(resolve, 10)) });
const blocked = handler({ onConnect: () => new Promise(() => {}) });
export default {
  fetch(request, env) {
    if (new URL(request.url).pathname === "/limited") return limited(request);
    if (new URL(request.url).pathname === "/blocked") return blocked(request);
    if (new URL(request.url).pathname === "/slow") return delayed(request);
    if (new URL(request.url).pathname === "/room") {
      return env.ROOM.get(env.ROOM.idFromName("test")).fetch(request);
    }
    return upgrade(request);
  },
};
