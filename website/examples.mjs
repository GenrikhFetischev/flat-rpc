import assert from "node:assert/strict";
import { execFileSync } from "node:child_process";
import { mkdtempSync, writeFileSync, appendFileSync, rmSync } from "node:fs";
import { tmpdir } from "node:os";

export async function examples(page, base) {
  async function blocks(name) {
    await page.goto(base + name + ".html");
    return page.locator("figure code").allTextContents();
  }
  const [
    setup,
    schema,
    manifest,
    build,
    handler,
    compile,
    client,
    run,
    expected,
  ] = await blocks("tutorial");
  const dir = mkdtempSync(tmpdir() + "/flat-rpc-docs-");
  const cwd = dir + "/hello-notes";

  const shell = (command, where = cwd, stderr = "inherit") =>
    execFileSync("sh", ["-ec", command], {
      cwd: where,
      encoding: "utf8",
      stdio: ["ignore", "pipe", stderr],
      env: {
        ...process.env,
        // Vite preview sets production mode, but the tagged example needs tsc and Playwright.
        NODE_ENV: "development",
        CARGO_INSTALL_ROOT: dir,
        PATH: dir + "/bin:" + process.env.PATH,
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
    const [method, check, implementation, append, rebuild, last] =
      await blocks("extend");
    save("schema.fbs", schema.replace(/}\s*$/, method + "\n}"));
    assert.throws(() => shell(check, cwd, "pipe"), /preview/);
    save(
      "src/main.rs",
      handler.replace("impl Notes for Store {", "$&\n" + implementation),
    );
    appendFileSync(cwd + "/client.mjs", append + "\n");
    assert.equal(shell(rebuild), expected + "\n" + last);
    const [, offline] = await blocks("reference");
    shell(offline);
    const [browser] = await blocks("browser");
    shell(browser, dir);
  } finally {
    rmSync(dir, { recursive: true, force: true });
  }
}
