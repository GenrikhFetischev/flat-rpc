import { connectWebSocket } from "flat-rpc/websocket";
import { createClient } from "../generated/desk/rpc-client.js";
const el = (id) => document.getElementById(id);
el("host").textContent = (HOST === "node" ? "Node.js" : "Rust") + " responder";
let token, connection, api;
function inspect(next) {
  return async (route, bytes, options) => {
    const start = performance.now();
    let outcome = "OK";
    try {
      return await next(route, bytes, options);
    } catch (error) {
      outcome = error.remoteCode ?? error.code;
      throw error;
    } finally {
      const row = document.createElement("div");
      const name = document.createElement("span");
      name.textContent = route;
      row.append(
        name,
        outcome + " · " + Math.round(performance.now() - start) + " ms",
      );
      const log = el("log");
      log.prepend(row);
      if (log.childElementCount > 30) log.lastChild.remove();
    }
  };
}
async function run(action) {
  document.body.inert = true;
  const status = el("status");
  status.className = "";
  status.textContent = "Working…";
  try {
    if (!token) throw Error("Choose a demo account");
    if (!connection) {
      connection = await connectWebSocket("ws://127.0.0.1:" + PORT);
      api = createClient(connection.call, [inspect]).workspace;
    }
    status.textContent = await action();
  } catch (error) {
    status.className = "error";
    status.textContent = error.message;
    if (error.code !== "Application") {
      connection?.close();
      connection = null;
    }
  } finally {
    document.body.inert = false;
  }
}
function edit(note) {
  el("title").value = note?.key ?? "";
  el("body").value = note?.text ?? "";
  el("title").readOnly = !!note;
  el("save").textContent = note ? "Save" : "Create";
  el("remove").hidden = !note;
  for (const b of el("list").children)
    b.classList.toggle("current", b.textContent === note?.key);
}
async function search() {
  const { notes } = await api.search({ token, term: el("term").value });
  el("count").textContent = notes.length
    ? notes.length + (notes.length === 1 ? " note" : " notes")
    : "No notes";
  el("list").replaceChildren(
    ...notes.map(({ key }) => {
      const b = document.createElement("button");
      b.textContent = key;
      b.setAttribute("aria-label", key);
      b.classList.toggle("current", key === el("title").value);
      b.onclick = () =>
        run(async () => {
          edit(await api.get({ token, key, text: "" }));
          return "Opened";
        });
      return b;
    }),
  );
  return "Ready";
}
for (const button of document.querySelectorAll("nav button")) {
  button.onclick = () => {
    token = button.textContent.toLowerCase() + "-demo";
    for (const b of document.querySelectorAll("nav button"))
      b.setAttribute("aria-pressed", String(button === b));
    for (const id of ["list", "count", "log"]) el(id).replaceChildren();
    el("term").value = "";
    edit();
    run(search);
  };
}
document.querySelector("form").onsubmit = (e) => {
  e.preventDefault();
  run(search);
};
el("new").onclick = () => {
  edit();
  el("status").textContent = "New note";
  el("title").focus();
};
el("save").onclick = () =>
  run(async () => {
    const updating = el("title").readOnly;
    edit(
      await api[updating ? "update" : "create"]({
        token,
        key: el("title").value,
        text: el("body").value,
      }),
    );
    el("term").value = "";
    await search();
    return updating ? "Saved" : "Created";
  });
el("remove").onclick = () => {
  if (confirm("Delete this note?"))
    run(async () => {
      await api.delete({ token, key: el("title").value, text: "" });
      edit();
      await search();
      return "Deleted";
    });
};
