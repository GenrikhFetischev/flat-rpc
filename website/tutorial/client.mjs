import { execFileSync } from "node:child_process";
import { createNotesClient } from "./dist/rpc.js";

const notes = createNotesClient(async (route, input) => {
  console.log(route);
  return execFileSync("./target/debug/hello-notes", [route], { input });
});

const key = { key: "hello" };
console.log((await notes.get(key)).text);
console.log((await notes.exists(key)).exists);
console.log((await notes.exists({ key: "missing" })).exists);
