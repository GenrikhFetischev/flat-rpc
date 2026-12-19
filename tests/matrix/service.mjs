import { createServer, ApplicationError } from "flat-rpc/server";
import { WorkspaceService } from "./generated/desk/rpc-server.js";

const notes = new Map();
function read({ token, key }) {
  if (token !== "ada-demo") throw new ApplicationError(1003, "Sign in");
  return notes.get(key);
}
function write(entry) {
  read(entry);
  const note = { key: entry.key, text: entry.text };
  notes.set(entry.key, note);
  return note;
}
export const rpc = createServer().register(WorkspaceService, {
  create: write,
  update: write,
  get: read,
  delete(entry) {
    const note = read(entry);
    notes.delete(entry.key);
    return note;
  },
  search(query) {
    read(query);
    return { notes: [...notes.values()].filter(note => note.text.includes(query.term)) };
  },
});
