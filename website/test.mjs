import { playground } from "./playground.test.mjs";
import { checkLinks } from "./checks.mjs";
import { examples } from "./examples.mjs";
import { chromium } from "playwright";
import { preview } from "vite";
import assert from "node:assert/strict";

const server = await preview({
  root: "docs/.vitepress",
  base: "/flat-rpc/",
  preview: { port: 0, host: "127.0.0.1" },
});
const browser = await chromium.launch();
try {
  const page = await browser.newPage();
  const base = `http://127.0.0.1:${server.httpServer.address().port}/flat-rpc/`;
  await playground(page, base);
  const links = new Set();
  const upcoming = ["next", "hosts", "operations", "playground"];
  const pages = ["index", "tutorial", "extend", "browser", "reference", "alpha", ...upcoming];
  for (const width of [360, 1280]) {
    const anchors = new Map();
    const fragments = new Set();
    await page.setViewportSize({ width, height: 800 });
    for (const name of pages) {
      const response = await page.goto(base + name + ".html");
      assert.equal(response.status(), 200);
      assert.equal(
        await page.locator("nav [aria-current]").getAttribute("href"),
        name + ".html",
      );
      assert(
        await page.evaluate(
          () => document.documentElement.scrollWidth <= innerWidth,
        ),
        name,
      );
      for (const id of await page.locator("[id]").evaluateAll(nodes => nodes.map(node => node.id))) {
        const href = page.url() + "#" + id;
        anchors.set(href, (anchors.get(href) ?? 0) + 1);
      }
      for (const href of await page
        .locator("a")
        .evaluateAll((links) => links.map((a) => a.href))) {
        if (href.startsWith("https://")) {
          links.add(href);
          continue;
        }
        const url = new URL(href);
        assert(
          pages.some((id) => href.split("#")[0] === base + id + ".html"),
          href,
        );
        if (url.hash) fragments.add(href);
      }
      const version = page.getByLabel("Version", { exact: true });
      const release = name === "alpha" ? "0.2.0-alpha.3" : "0.1.0-beta.1";
      assert.equal(await version.inputValue(), upcoming.includes(name) ? "Next" : release);
      if (name !== "playground") {
        const examples = page.locator("figure code");
        for (const example of await examples.all()) {
          const label = await example.evaluate(node =>
            node.closest("figure").querySelector("figcaption").firstChild.textContent.trim(),
          );
          if (["Expected output", "Last four lines"].includes(label)) continue;
          const colors = await example.evaluate(node =>
            [...new Set([...node.querySelectorAll("span")].map(span => getComputedStyle(span).color))],
          );
          assert(colors.length > 1, label + " should have syntax highlighting");
        }
        await page.locator("figure button").first().click();
        await page
          .getByRole("button", { name: /Copied|Selected/ })
          .waitFor({ timeout: 2000 });
      }
      console.log(width, name);
    }
    for (const href of fragments) assert.equal(anchors.get(href), 1, href);
  }
  await page.getByLabel("Version").selectOption("0.1.0-beta.1");
  await page.waitForURL(base + "index.html");
  await page.getByLabel("Version").selectOption("0.2.0-alpha.3");
  await page.waitForURL(base + "alpha.html");
  await page.getByLabel("Version").selectOption("Next");
  await page.waitForURL(base + "next.html");
  await page.setViewportSize({ width: 1920, height: 1000 });
  const width = page.getByLabel("Reading width");
  const articleWidth = () => page.locator("main").evaluate(node => node.clientWidth);
  const standard = await articleWidth();
  assert(standard >= 1000);
  await width.selectOption("compact");
  assert(await articleWidth() < standard);
  await width.selectOption("wide");
  assert(await articleWidth() > 1400);
  await page.reload();
  await page.locator('.layout[data-width="wide"]').waitFor();
  assert.equal(await width.inputValue(), "wide");
  await page.setViewportSize({ width: 360, height: 800 });
  assert(await page.evaluate(() => document.documentElement.scrollWidth <= innerWidth));
  await page.setViewportSize({ width: 1280, height: 800 });
  await width.selectOption("standard");
  checkLinks(links);
  await examples(page, base);
} finally {
  await browser.close();
  server.httpServer.close();
}
