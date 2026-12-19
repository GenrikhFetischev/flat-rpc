import { readFileSync } from "node:fs";
import { snippets } from "./checks.mjs";

export function guide(name) {
  const markdown = readFileSync(new URL(`docs/${name}.md`, import.meta.url), "utf8");
  const blocks = markdown.matchAll(/^```([^\n]+)\n([\s\S]*?)\n```$/gm);
  return snippets(Array.from(blocks, ([, label, code]) => ({ label, code })));
}
