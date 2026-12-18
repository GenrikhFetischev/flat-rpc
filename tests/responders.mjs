import { execFileSync } from "node:child_process";
import { mkdtempSync, rmSync, writeFileSync } from "node:fs";

const dir = mkdtempSync("./responders-");
try {
  execFileSync("target/debug/flat-rpc", ["generate", "examples/notes/schema.fbs", "--ts", dir, "--ts-role", "server", "--offline"]);
  execFileSync("target/debug/flat-rpc", ["generate", "examples/notes/schema.fbs", "--ts", dir + "/caller", "--offline"]);
  execFileSync("target/debug/flat-rpc", ["generate", "examples/notes/schema.fbs", "--ts", dir + "/both", "--ts-role", "both", "--offline"]);
  execFileSync("target/debug/flat-rpc", ["generate", "tests/integration/scalars/schema.fbs", "--ts", dir + "/compound", "--ts-role", "both", "--offline"]);
  writeFileSync(dir + "/package.json", JSON.stringify({ type: "module" }));
  for (const module of ["/caller/rpc.ts", "/both/rpc-client.ts"]) {
    const files = execFileSync("node_modules/.bin/tsc", ["--listFilesOnly", "--module", "nodenext", dir + module], { encoding: "utf8" });
    if (/rpc-server.ts|flat-rpc\/dist\/server.d.ts/.test(files)) throw Error("caller depends on responder");
  }

  writeFileSync(dir + "/handler.ts", `
import { EchoService, createClient as echoClient } from "./compound/rpc.js";
const draw = EchoService.methods.draw;
let flagReads = 0;
const flags = [false];
Object.defineProperty(flags, 0, { get: () => ++flagReads === 1 ? false : "false" });
if (draw.decode(draw.encode({ flags })).flags?.[0] !== false || flagReads !== 1)
  throw Error("encoded a different vector than validated");
echoClient(async (_, bytes) => draw.encode(draw.decode(bytes))).echo.draw({
  points: [{ x: 1, y: 2 }],
  children: [{ shape: { type: "Text", value: { message: "child" } } }],
}).then(result => {
  const shape = result.children?.[0].shape;
  if (shape?.type !== "Text" || shape.value.message !== "child" || result.points?.[0].y !== 2)
    throw Error("compound round trip failed");
});
import { createClient } from "./both/rpc.js";
import { NotesService, type NotesHandler } from "./rpc.js";
class Notes implements NotesHandler {
  prefix = "";
  get(request: { key: string | null }) { return { text: this.prefix + request.key }; }
  async exists() { return { exists: true }; }
}
import { createServer } from "flat-rpc/server";
import { connectInMemory } from "flat-rpc/testing";
const server = createServer().register(NotesService, new Notes());
const connection = connectInMemory(server);
const result = await createClient(connection.call).notes.get({ key: "sample" });
if (result.text !== "sample") throw Error("framed round trip failed");
let rejected = false;
try { server.register(NotesService, new Notes()); } catch { rejected = true; }
if (!rejected) throw Error("duplicate service accepted");
const scoped = createServer<{ user: string }>();
scoped.register(NotesService, {
  async get(request, ctx) {
    await Promise.resolve();
    return { text: ctx.state.user + ":" + ctx.id + ":" + request.key };
  },
  exists: new Notes().exists,
});
const users = await Promise.all(["a", "b"].map(async user => {
  const local = connectInMemory(scoped, () => ({ user }));
  const reply = await createClient(local.call).notes.get({ key: "x" });
  local.close();
  return reply.text;
}));
if (users.join() !== "a:1:x,b:1:x") throw Error("connection identity leaked");
const trace: string[] = [];
const layer = (name: string) => async (_: unknown, next: () => Promise<void>) => {
  trace.push(name);
  await next();
  trace.push("-" + name);
};
const wrapped = createServer().use(layer("a")).use(layer("b")).register(NotesService, {
  get() { trace.push("handler"); return {}; }, exists: new Notes().exists,
}, { middleware: [layer("c")], methods: { get: { middleware: [layer("d")] } } });
const local = connectInMemory(wrapped);
await createClient(local.call).notes.get({});
if (trace.join() !== "a,b,c,d,handler,-d,-c,-b,-a") throw Error(trace.join());
local.close();
const { ApplicationError } = await import("flat-rpc/server");
const { RpcError } = await import("flat-rpc");
async function fails(call: Promise<unknown>, code: string, message: string) {
  try { await call; } catch (error) {
    if (error instanceof RpcError && error.code === code && error.message === message) return;
    throw error;
  }
  throw Error("expected " + code);
}
const failing = connectInMemory(createServer().register(NotesService, {
  get() { throw new ApplicationError(1001, "denied"); },
  exists: new Notes().exists,
}));
const notes = createClient(failing.call).notes;
await fails(notes.get({}), "Application", "denied");
const bad = connectInMemory(createServer().register(NotesService, {
  // @ts-expect-error invalid JavaScript result
  get() { return { text: 42 }; },
  async exists() { throw Error("secret"); },
}));
await fails(createClient(bad.call).notes.get({}), "Internal", "Internal");
await fails(createClient(bad.call).notes.exists({}), "Internal", "Internal");
bad.close();
await fails(failing.call("notes.Notes.Get", new Uint8Array(4)), "InvalidRequest", "InvalidRequest");
await fails(failing.call("notes.Notes.Missing", new Uint8Array()), "UnknownMethod", "UnknownMethod");
if (!(await notes.exists({})).exists) throw Error("failed call broke connection");
failing.close();
const denied = connectInMemory(createServer().use(async () => {
  throw new ApplicationError(1002, "forbidden");
}).register(NotesService, new Notes()));
await fails(denied.call("notes.Notes.Get", new Uint8Array()), "Application", "forbidden");
denied.close();
const isolated = connectInMemory(createServer<{ count: number }>().register(NotesService, {
  get(_, ctx) { return { text: String(++ctx.state.count) }; },
  exists: new Notes().exists,
}), () => ({ count: 0 }));
const perCall = createClient(isolated.call).notes;
if ((await perCall.get({})).text !== "1" || (await perCall.get({})).text !== "1")
  throw Error("shared call state");
isolated.close();
const alias = { name: "other", methods: { get: NotesService.methods.get } };
try {
  server.register(alias, new Notes());
  throw Error("duplicate route accepted");
} catch (error) {
  if (!(error instanceof Error && error.message.includes("notes.Notes.Get"))) throw error;
}
server.register({ name: "other", methods: { get: { ...alias.methods.get, route: "other.Get" } } }, new Notes());
const returnedError = connectInMemory(createServer().register(NotesService, {
  // @ts-expect-error a JavaScript handler can accidentally return an Error
  get() { return new Error("failed"); },
  exists: new Notes().exists,
}));
await fails(createClient(returnedError.call).notes.get({}), "Internal", "Internal");
returnedError.close();
connection.close();
const handlers: NotesHandler = {
  get(request, ctx) { return { key: request.key, text: ctx.route }; },
  exists: new Notes().exists,
};
// @ts-expect-error a handler must produce the method's response
const invalid: NotesHandler["get"] = () => ({ text: 42 });
if (NotesService.methods.get.route !== "notes.Notes.Get") throw Error("wrong route");
const { get, exists } = NotesService.methods;
let reads = 0;
const changingReply = {
  get exists(): boolean | undefined {
    return ++reads === 1 ? undefined : "false" as unknown as boolean;
  },
};
createClient(async () => exists.encode(changingReply)).notes.exists({}).then(result => {
  if (reads !== 1 || result.exists !== false) throw Error("encoded a different value than validated");
});
for (const value of [42, [], { exists: "true" }]) {
  try {
    // @ts-expect-error plain JavaScript can supply malformed replies
    exists.encode(value);
    throw Error("accepted invalid reply");
  } catch (error) {
    if (!(error instanceof TypeError)) throw error;
  }
}
try {
  get.decode(new Uint8Array(4));
  throw Error("accepted truncated request");
} catch (error) {
  if (!(error instanceof RangeError)) throw error;
}
const caller = createClient(async (_, bytes) => {
  const shifted = new Uint8Array(bytes.length + 1);
  shifted.set(bytes, 1);
  return get.encode(new Notes().get(get.decode(shifted.subarray(1))));
});
caller.notes.get({ key: "sample" }).then(note => {
  if (note.text !== "sample") throw Error("round trip failed");
});
`);
  execFileSync("node_modules/.bin/tsc", ["--strict", "--target", "es2022", "--module", "nodenext", dir + "/handler.ts"], { stdio: "inherit" });
  execFileSync(process.execPath, [dir + "/handler.js"]);
} finally {
  rmSync(dir, { recursive: true });
}
