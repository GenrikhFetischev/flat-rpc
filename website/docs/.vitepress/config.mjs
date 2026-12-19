import { fileURLToPath } from "node:url";
import { basename } from "node:path";
import { defineConfig } from "vitepress";

const runtime = fileURLToPath(new URL("../../../packages/flat-rpc/src/", import.meta.url));

// FlatBuffers declarations used by the Notes examples.
const flatbuffers = {
  name: "flatbuffers",
  scopeName: "source.fbs",
  patterns: [
    { match: "//.*$", name: "comment.line" },
    { match: "\\b(namespace|table|rpc_service)\\b", name: "keyword.control" },
    { match: "\\b(string|bool)\\b", name: "storage.type" },
    { match: "\\b[A-Z]\\w*(?=\\()", name: "entity.name.function" },
    { match: "\\b[A-Z]\\w*", name: "entity.name.type" },
  ],
};

function language(label, source) {
  const file = label.split(" · ")[0];
  if (file.endsWith(".fbs")) return "flatbuffers";
  if (file.endsWith(".rs")) return "rust";
  if (file.endsWith(".toml")) return "toml";
  if (file === "TypeScript") return "typescript";
  if (file.endsWith(".mjs") || source?.endsWith(".js")) return "javascript";
  if (file === "Expected output" || file === "Last four lines") return "text";
  return "shellscript";
}

export default defineConfig({
  title: "flat-rpc",
  vite: {
    resolve: {
      alias: {
        "flat-rpc/server": runtime + "server.ts",
        "flat-rpc/wire": runtime + "wire.ts",
        "flat-rpc/verify": runtime + "verify.ts",
        "flat-rpc": runtime + "client.ts",
        flatbuffers: fileURLToPath(
          new URL(
            "../../node_modules/flatbuffers/mjs/flatbuffers.js",
            import.meta.url,
          ),
        ),
      },
    },
  },
  base: "/flat-rpc/",
  markdown: {
    theme: "github-light",
    languages: [flatbuffers],
    preWrapper: false,
    preConfig(md) {
      // The fence label is the file to save or the command context.
      md.renderer.rules.fence = (tokens, index) => {
        const { info, content, meta } = tokens[index];
        const label = meta?.src ? basename(meta.src) : info.trim();
        const code = md.options.highlight(content, language(label, meta?.src), "");
        return `<figure><figcaption>${md.utils.escapeHtml(label)}<button type="button" aria-live="polite">Copy</button></figcaption>${code}</figure>\n`;
      };
    },
  },
});
