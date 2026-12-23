import { snippets } from "./checks.mjs";
import assert from "node:assert/strict";
import { execFileSync } from "node:child_process";
import { mkdtempSync, writeFileSync, appendFileSync, rmSync } from "node:fs";
import { tmpdir } from "node:os";

export async function examples(page, base) {
  async function blocks(name) {
    await page.goto(base + name + ".html");
    return snippets(
      await page.locator("figure").evaluateAll((figures) =>
        figures.map((figure) => ({
          label: figure
            .querySelector("figcaption")
            .firstChild.textContent.trim(),
          code: figure.querySelector("code").textContent,
        })),
      ),
    );
  }
  const tutorial = await blocks("tutorial");
  const extend = await blocks("extend");
  const reference = await blocks("reference");
  const browser = await blocks("browser");
  const alpha = await blocks("alpha");
  const setup = tutorial("Terminal · Create project");
  const schema = tutorial("schema.fbs");
  const manifest = tutorial("Cargo.toml");
  const build = tutorial("build.rs");
  const handler = tutorial("src/main.rs");
  const compile = tutorial("Terminal · Compile");
  const client = tutorial("client.mjs");
  const run = tutorial("Terminal · Send calls");
  const expected = tutorial("Expected output");
  const method = extend("schema.fbs · addition");
  const check = extend("Terminal · Check trait");
  const implementation = extend("src/main.rs · addition");
  const append = extend("client.mjs · append");
  const rebuild = extend("Terminal · Run preview");
  const last = extend("Last four lines");
  const dir = mkdtempSync(tmpdir() + "/flat-rpc-docs-");
  const cwd = dir + "/hello-notes";

  const shell = (command, where = cwd, stderr = "inherit", tools = dir) =>
    execFileSync("sh", ["-ec", command], {
      cwd: where,
      encoding: "utf8",
      stdio: ["ignore", "pipe", stderr],
      env: {
        ...process.env,
        // Vite preview sets production mode, but the tagged example needs tsc and Playwright.
        NODE_ENV: "development",
        CARGO_INSTALL_ROOT: tools,
        PATH: tools + "/bin:" + process.env.PATH,
      },
    }).trim();
  try {
    shell(setup, dir);
    const save = (path, text) => writeFileSync(cwd + "/" + path, text + "\n");
    save("schema.fbs", schema);
    save("Cargo.toml", manifest);
    save("build.rs", build);
    save("src/main.rs", handler);
    save("client.mjs", client);
    shell(compile);
    assert.equal(shell(run), expected);
    save("schema.fbs", schema.replace(/}\s*$/, method + "\n}"));
    assert.throws(() => shell(check, cwd, "pipe"), /preview/);
    save(
      "src/main.rs",
      handler.replace("impl Notes for Store {", "$&\n" + implementation),
    );
    appendFileSync(cwd + "/client.mjs", append + "\n");
    assert.equal(shell(rebuild), expected + "\n" + last);
    shell(reference("Terminal"));
    shell(browser("Terminal"), dir);
    const tools = dir + "/alpha";
    shell(alpha("Install alpha.3"), dir, "inherit", tools);
    assert.equal(shell(alpha("Run Echo"), dir, "inherit", tools).split("\n").at(-1), "hello");
  } finally {
    rmSync(dir, { recursive: true, force: true });
  }
}
