import WebSocket from "ws";
import { chromium } from "playwright";
import test from "node:test";
import assert from "node:assert/strict";
import { spawn, execFileSync } from "node:child_process";
import { createInterface } from "node:readline";
import { once } from "node:events";

for (const host of ["rust", "node"])
  test(host, { timeout: 30000 }, async (t) => {
    const app = spawn(process.execPath, ["workspace/start.mjs", host], {
      stdio: ["pipe", "pipe", "inherit"],
    });
    t.after(() => app.stdin.end());
    const [line] = await Promise.race([
      once(createInterface({ input: app.stdout }), "line"),
      once(app, "exit").then(() => {
        throw Error("startup failed");
      }),
    ]);
    const [origin, port] = line.split(" ");
    const foreign = new WebSocket("ws://127.0.0.1:" + port, {
      origin: "http://untrusted.invalid",
    });
    await assert.rejects(once(foreign, "open"), /403/);
    const cli = (token, ...args) =>
      execFileSync("target/debug/examples/notes", [port, ...args], {
        env: { ...process.env, NOTES_TOKEN: token },
        encoding: "utf8",
        stdio: "pipe",
        timeout: 5000,
      });
    assert.throws(() => cli("invalid", "search"), /Sign in/);
    assert.equal(cli("ada-demo", "search"), "");
    const ada = (...args) => cli("ada-demo", ...args);
    const leo = (...args) => cli("leo-demo", ...args);
    for (const key of ["A\nB", "A\rB"])
      assert.throws(() => ada("create", key, "bad"), /single-line/);
    const original = "Launch\tReview proposal\n";
    assert.equal(ada("create", "Launch", "Review proposal"), original);
    assert.equal(ada("get", "Launch"), original);
    assert.equal(ada("search", "proposal"), original);
    assert.equal(leo("search"), "");
    assert.throws(() => leo("get", "Launch"), /Private note/);
    assert.throws(() => leo("update", "Launch", "Modified"), /Private note/);
    assert.throws(() => leo("delete", "Launch"), /Private note/);
    assert.throws(() => ada("create", "Launch", "Duplicate"), /already exists/);
    assert.equal(ada("get", "Launch"), original);
    assert.equal(ada("update", "Launch", "Done"), "Launch\tDone\n");
    assert.equal(ada("search", "proposal"), "");
    assert.equal(ada("delete", "Launch"), "Launch\tDone\n");
    assert.throws(() => ada("get", "Launch"), /Note missing/);
    const browser = await chromium.launch({
      channel: process.env.BROWSER_CHANNEL,
    });
    t.after(() => browser.close());
    const page = await browser.newPage();
    page.setDefaultTimeout(5000);
    await page.goto(origin);
    const click = (name) =>
      page.getByRole("button", { name, exact: true }).click();
    const fill = (label, text) =>
      page.getByLabel(label, { exact: true }).fill(text);
    const see = (text) =>
      page.getByText(text, { exact: true }).first().waitFor();
    await click("Ada");
    await fill("Title", "Field notes");
    await fill("Text", "First draft");
    await click("Create");
    await see("Created");
    assert.equal(ada("get", "Field notes"), "Field notes\tFirst draft\n");
    await fill("Text", "Walk along the river");
    await click("Save");
    await see("Saved");
    await click("Leo");
    await see("No notes");
    assert.ok(
      !(await page.locator("body").innerText()).includes("Field notes"),
    );
    await fill("Title", "Field notes");
    await click("Create");
    await see("Private note");
    await fill("Title", "Shopping");
    await click("Create");
    await see("Created");
    ada("create", "Reading list", "The Left Hand of Darkness");
    ada("create", "Studio", "Pick up prints on Friday");
    await click("Ada");
    await fill("Search notes", "river");
    await click("Search");
    await see("1 note");
    await click("Field notes");
    await see("Opened");
    assert.equal(
      await page.getByLabel("Text", { exact: true }).inputValue(),
      "Walk along the river",
    );
    await see("desk.Workspace.Get");
    assert.doesNotMatch(await page.locator("body").innerText(), /-demo/);
    await fill("Search notes", "");
    await click("Search");
    await see("3 notes");
    for (const width of [1280, 390]) {
      await page.setViewportSize({ width, height: 820 });
      assert.ok(
        await page.evaluate(
          () => document.documentElement.scrollWidth <= innerWidth,
        ),
      );
      await page.screenshot({
        path: "target/" + host + "-" + width + ".png",
        fullPage: true,
      });
    }
    page.on("dialog", (d) => d.accept());
    await click("Delete");
    await see("Deleted");
    assert.throws(() => ada("get", "Field notes"), /Note missing/);
  });
