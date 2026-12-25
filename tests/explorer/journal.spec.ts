import { expect, test, type Page } from "@playwright/test";
declare const process: { env: { FIXTURE_PASSWORD: string; FIXTURE_ADMIN: string } };
const { env } = process;

const button = (page: Page, name: string) => page.getByRole("button", { name, exact: true });
async function login(page: Page) {
  await page.goto("/");
  await page.getByLabel("Login").fill("demo");
  await page.getByLabel("Password").fill(env.FIXTURE_PASSWORD!);
  await button(page, "Sign in").click();
  await expect(page.getByRole("listbox")).toBeVisible();
  await expect(page.getByText("Live", { exact: true })).toBeVisible({ timeout: 12000 });
}
test("virtual timeline, scope, navigation, filters and private views", async ({ page }) => {
  await login(page);
  await expect(page.getByLabel("Operation", { exact: true })).not.toContainText("Private fixture");
  const box = page.getByRole("listbox");
  await expect(box.getByRole("option").first()).toBeVisible();
  expect(await box.getByRole("option").count()).toBeLessThan(30);
  await box.focus();
  await box.press("End");
  await expect(box.getByRole("option", { selected: true })).toHaveAttribute("aria-posinset", "100");
  await box.press("Enter");
  await expect(page.getByRole("heading", { name: "Selected event" })).toBeFocused();
  await page.keyboard.press("Escape");
  await expect(box).toBeFocused();
  await button(page, "Earlier events").click();
  await expect(page.getByText("Page 2")).toBeVisible();
  await button(page, "Previous").click();
  await button(page, "Time ↓").click();
  await expect(button(page, "Time ↑")).toBeVisible();
  await page.getByLabel("Type", { exact: true }).fill("review");
  await button(page, "Apply").click();
  await button(page, "Save view").click();
  await page.getByLabel("View name").fill("Reviews only");
  await button(page, "Save").click();
  await button(page, "Reviews only").click();
  await expect(page.getByLabel("Type", { exact: true })).toHaveValue("review");
  await expect(box.getByRole("option").first()).toContainText("review");
});

test("manual entry, live edits, conflict and correction history", async ({ page, browser }) => {
  test.setTimeout(60000);
  await login(page);
  const peer = await browser.newPage({ baseURL: "http://127.0.0.1:5189" });
  await login(peer);
  await button(page, "+ New event").click();
  await page.getByLabel("Summary").fill("Recorded by hand");
  await button(page, "Record event").click();
  await expect(peer.getByRole("option", { name: /Recorded by hand/ })).toBeVisible();
  await peer.getByRole("option", { name: /Recorded by hand/ }).click();
  await button(page, "Add note").click();
  await page.getByRole("textbox", { name: "Annotation", exact: true }).fill("First revision");
  await button(page, "Save note").click();
  await expect(button(peer, "Edit note")).toBeVisible({ timeout: 10000 });
  await button(peer, "Edit note").click();
  await peer.getByRole("textbox", { name: "Annotation", exact: true }).fill("Concurrent draft");
  await button(page, "Edit note").click();
  await page.getByRole("textbox", { name: "Annotation", exact: true }).fill("Second revision");
  await button(page, "Save note").click();
  await expect(peer.getByText("Second revision", { exact: true })).toBeVisible();
  await button(peer, "Save note").click();
  await expect(peer.getByRole("alert")).toContainText("version 2");
  await expect(peer.getByRole("textbox", { name: "Annotation", exact: true })).toHaveValue(
    "Concurrent draft",
  );
  await button(peer, "Keep draft and edit version 2").click();
  await expect(peer.getByRole("textbox", { name: "Annotation", exact: true })).toHaveValue(
    "Concurrent draft",
  );
  await button(peer, "Save note").click();
  await expect(page.getByText("Concurrent draft", { exact: true })).toBeVisible();
  await button(page, "Correct").click();
  await page.getByRole("textbox", { name: "Correction", exact: true }).fill("Updated summary");
  await page.getByLabel("Reason").fill("Transcription");
  await button(page, "Save correction").click();
  await button(page, "Edit correction").click();
  await page.getByRole("textbox", { name: "Correction", exact: true }).fill("Final summary");
  await button(page, "Save correction").click();
  await page.getByRole("article").filter({ hasText: "Final summary" }).getByText("History").click();
  await expect(page.getByRole("listitem").first()).toContainText("Updated summary");
  await expect(page.getByText("Recorded by hand", { exact: true }).last()).toBeVisible();
  await peer.close();
});

test("failed subscription resumes with the scoped checkpoint", async ({ page }) => {
  const checkpoints: string[] = [];
  await page.route("**/changes", async (route) => {
    checkpoints.push(route.request().headers()["last-event-id"]);
    if (checkpoints.length === 1) await route.abort();
    else await route.continue();
  });
  await login(page);
  expect(checkpoints.length).toBeGreaterThanOrEqual(2);
  expect(checkpoints[0]).toMatch(/^[a-f0-9-]+:[0-9]+$/);
  expect(checkpoints[1]).toEqual(checkpoints[0]);
});

test("mobile details preserve focus and scroll at 320px", async ({ page }) => {
  await page.setViewportSize({ width: 320, height: 650 });
  await login(page);
  const box = page.getByRole("listbox");
  await expect(box.getByRole("option").first()).toBeVisible();
  await box.press("End");
  await expect.poll(() => box.evaluate((el) => el.scrollTop)).toBeGreaterThan(0);
  await box.press("Enter");
  await expect(page.getByRole("heading", { name: "Selected event" })).toBeFocused();
  await expect(box).toBeHidden();
  expect(await page.evaluate(() => document.documentElement.scrollWidth)).toBeLessThanOrEqual(320);
  await button(page, "← Back to list").click();
  await expect(box).toBeFocused();
  expect(await box.evaluate((el) => el.scrollTop)).toBeGreaterThan(0);
  expect(await page.evaluate(() => document.documentElement.scrollWidth)).toBeLessThanOrEqual(320);
});

test("enrollment, membership, revocation, archive and creation", async ({ page, browser, request }) => {
  test.setTimeout(60000);
  await login(page);
  const root = await request.post("/api/v1/sessions", {
    data: { login: "root", password: env.FIXTURE_ADMIN },
  });
  const invite = await request.post("/api/v1/enrollments", {
    headers: { Authorization: "Bearer " + (await root.json()).secret },
    data: { login: "editor", may_create: false },
  });
  const { id, secret } = await invite.json();
  const member = await browser.newPage({ baseURL: "http://127.0.0.1:5189" });
  await member.goto("/");
  await button(member, "Enroll").click();
  await member.getByLabel("One-time code").fill(secret);
  const password = crypto.randomUUID();
  await member.getByLabel("New password").fill(password);
  await button(member, "Enroll").click();
  await member.getByLabel("Login").fill("editor");
  await member.getByLabel("Password").fill(password);
  await button(member, "Sign in").click();
  await expect(member.getByText("No operations yet")).toBeVisible();
  await button(page, "Manage").click();
  await page.getByLabel("Account ID").fill(id);
  await button(page, "Set membership").click();
  await expect(page.getByText("Membership saved")).toBeVisible();
  await button(member, "Refresh operations").click();
  await expect(member.getByRole("listbox")).toBeVisible();
  await expect(button(member, "+ New event")).toHaveCount(0);
  await page.locator(".row").filter({ hasText: id }).getByText("Remove").click();
  await expect(member.getByText("No operations yet")).toBeVisible({ timeout: 10000 });
  await expect(member.getByRole("listbox")).toHaveCount(0);
  await member.close();
  await button(page, "Archive operation").click();
  await expect(button(page, "Reopen operation")).toBeVisible();
  await expect(button(page, "+ New event")).toHaveCount(0);
  await button(page, "Reopen operation").click();
  await expect(button(page, "+ New event")).toBeVisible();
  await button(page, "Account").click();
  await page.getByLabel("Operation name").fill("Next review");
  await button(page, "Create operation").click();
  await expect(page.getByText("No events match this view.")).toBeVisible();
});

test("a live insert keeps the draft and sign out clears data immediately", async ({ page, request }) => {
  await login(page);
  const op = await page.getByLabel("Operation", { exact: true }).inputValue();
  const session = await request.post("/api/v1/sessions", {
    data: { login: "demo", password: env.FIXTURE_PASSWORD },
  });
  await button(page, "Add note").click();
  const draft = page.getByRole("textbox", { name: "Annotation", exact: true });
  await draft.fill("Unsaved draft");
  const response = await request.post("/api/v1/operations/" + op + "/events:batch", {
    headers: {
      Authorization: "Bearer " + (await session.json()).secret,
      "Idempotency-Key": crypto.randomUUID(),
    },
    data: {
      schema_version: 1,
      events: [
        { event_type: "note", summary: "Incoming record", occurred_at: new Date().toISOString() },
      ],
    },
  });
  expect(response.status()).toBe(201);
  await expect(page.getByRole("option", { name: /Incoming record/ })).toBeVisible();
  await expect(draft).toHaveValue("Unsaved draft");
  await page.route("**/session", (route) => route.abort());
  await button(page, "Sign out").click();
  await expect(page.getByLabel("Login")).toBeVisible();
  await expect(page.getByRole("listbox")).toHaveCount(0);
  await expect(page.getByText(/Server logout could not be confirmed/)).toBeVisible();
});
