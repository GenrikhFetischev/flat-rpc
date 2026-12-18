import { execFileSync } from "node:child_process";
import { mkdtempSync, rmSync, writeFileSync } from "node:fs";

const dir = mkdtempSync("./responders-");
try {
  execFileSync("target/debug/flat-rpc", ["generate", "examples/notes/schema.fbs", "--ts", dir, "--ts-role", "server", "--offline"]);
  execFileSync("target/debug/flat-rpc", ["generate", "examples/notes/schema.fbs", "--ts", dir + "/caller", "--offline"]);
  execFileSync("target/debug/flat-rpc", ["generate", "examples/notes/schema.fbs", "--ts", dir + "/both", "--ts-role", "both", "--offline"]);
  execFileSync("target/debug/flat-rpc", ["generate", "tests/integration/scalars/schema.fbs", "--ts", dir + "/compound", "--ts-role", "both", "--offline"]);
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
  get(request: { key: string | null }) { return { text: request.key }; }
  async exists() { return { exists: true }; }
}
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
