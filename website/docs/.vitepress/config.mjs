import { defineConfig } from "vitepress";

export default defineConfig({
  title: "flat-rpc",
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
