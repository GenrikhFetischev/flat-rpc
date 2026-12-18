import "./build.mjs";
import { chromium } from "../examples/notes/node_modules/playwright/index.mjs";
import { pathToFileURL } from "node:url";
import { resolve } from "node:path";
import { existsSync } from "node:fs";
import assert from "node:assert/strict";

const browser = await chromium.launch();
try {
  const page = await browser.newPage();
  for (const width of [360,1280]) {
    await page.setViewportSize({width,height:800});
    for (const name of ["index","tutorial","extend","browser","reference"]) {
      await page.goto(pathToFileURL(resolve("../target/pages",name+".html")).href);
      assert.equal(await page.locator("nav [aria-current]").getAttribute("href"),name+".html");
      assert(await page.evaluate(() => document.documentElement.scrollWidth <= innerWidth),name);
      for (const link of await page.locator("a").all()) {
        const href = await link.getAttribute("href");
        if (!href.startsWith("https://")) assert(existsSync("../target/pages/"+href),href);
      }
      const copy = page.locator("figure button").first();
      await copy.click();
      await page.getByRole("button",{name:/Copied|Selected/}).waitFor({timeout:2000});
      console.log(width,name);
    }
  }
} finally {
  await browser.close();
}
