// Deno resolves relative .js imports literally, including imports inside .d.ts files.
// Point each emitted module to the matching declaration without changing runtime imports.
import { readFileSync, readdirSync, writeFileSync } from "node:fs";

for (const name of readdirSync("dist")) {
  if (!name.endsWith(".d.ts")) continue;
  const path = "dist/" + name.replace(/\.d\.ts$/, ".js");
  const source = readFileSync(path, "utf8");
  const directive = `// @ts-self-types="./${name}"\n`;
  if (!source.startsWith(directive)) writeFileSync(path, directive + source);
}
