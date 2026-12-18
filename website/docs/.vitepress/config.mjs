import { fileURLToPath } from "node:url";
import { defineConfig } from "vitepress";

const runtime = fileURLToPath(new URL("../../../packages/flat-rpc/src/", import.meta.url));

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
    config(md) {
      // The fence label is the file to save or the command context.
      md.renderer.rules.fence = (tokens, index) => {
        const { info, content } = tokens[index];
        const escape = md.utils.escapeHtml;
        return `<figure v-pre><figcaption>${escape(info.trim())}<button type="button" aria-live="polite">Copy</button></figcaption><pre><code>${escape(content.trimEnd())}</code></pre></figure>\n`;
      };
    },
  },
});
