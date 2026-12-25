import { expect, test } from "@playwright/test";

test("health and local shell", async ({ page, request }) => {
  for (const probe of ["live", "ready"]) {
    const response = await request.get("http://127.0.0.1:3000/health/" + probe);
    expect(response.status()).toBe(204);
    expect(await response.text()).toBe("");
  }
  await page.goto("http://127.0.0.1:5173");
  await expect(page.getByRole("heading", { name: "Muninn" })).toBeVisible();
  await expect(page.getByRole("main")).toContainText("Sign in");
  await expect(page.getByLabel("Password")).toHaveAttribute("type", "password");
  await expect(page.getByRole("listbox")).toHaveCount(0);
});

test("the shell fits a narrow viewport", async ({ page }) => {
  await page.setViewportSize({ width: 320, height: 568 });
  await page.goto("http://127.0.0.1:5173");
  await expect(page.getByRole("heading", { name: "Muninn" })).toBeVisible();
  expect(await page.evaluate(() => document.documentElement.scrollWidth)).toBeLessThanOrEqual(320);
});
