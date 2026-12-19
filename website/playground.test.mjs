import assert from "node:assert/strict";

export async function playground(page, base) {
  await page.goto(base + "playground.html");
  page.setDefaultTimeout(3000);
  await page.context().setOffline(true);
  try {
    await page.getByLabel("Request JSON").fill('{"key":"café"}');
    await page.getByRole("button", { name: "Run call" }).click();
    await page.getByRole("status").getByText(/café/).waitFor();
    assert.match(
      await page.getByLabel("Request frame").innerText(),
      /01 01 0f 00 01 00 00 00/,
    );
    assert.match(
      await page.getByLabel("Reply frame").innerText(),
      /01 02 00 00 01 00 00 00/,
    );
    const run = page.getByRole("button", { name: "Run call" });
    const outcome = page.getByLabel("Outcome");
    await outcome.selectOption({ label: "Application error" });
    await run.click();
    await page.getByRole("status").getByText(/1001/).waitFor();
    assert.match(
      await page.getByLabel("Reply frame").innerText(),
      /01 03 00 00/,
    );
    await outcome.selectOption({ label: "Timeout" });
    await run.click();
    await page
      .getByRole("status")
      .getByText(/Timeout/)
      .waitFor();
    assert.equal(await page.getByLabel("Reply frame").count(), 0);
    await outcome.selectOption({ label: "Success" });
    await page.getByLabel("Method").selectOption("exists");
    await run.click();
    await page.getByRole("status").getByText(/false/).waitFor();
    assert.match(
      await page.getByLabel("Request frame").innerText(),
      /64 B.*32 B.*15 B/s,
    );
    await page.getByText("Inspect source").click();
    await page.getByText(/rpc_service Notes/).waitFor();
    await page.locator("details code span[style]").first().waitFor();
    await page.getByLabel("Source file").selectOption("call.js");
    await page.locator("code").filter({ hasText: "createServer" }).waitFor();
    for (const invalid of ["{", "null", '{"key":1}']) {
      await page.getByLabel("Request JSON").fill(invalid);
      await run.click();
      await page
        .getByRole("status")
        .getByText(/Invalid request/)
        .waitFor();
      assert.equal(await page.getByLabel("Request frame").count(), 0);
    }
  } finally {
    await page.context().setOffline(false);
    page.setDefaultTimeout(30000);
  }
}
