import fs from "node:fs";
import { expect, test, type Page } from "@playwright/test";
import { CODE_FILE, visAdminEmail } from "./paths.mjs";

const ORIGIN = "http://127.0.0.1:18090";

/** Every admin nav page. */
const PAGES = [
  "/clients",
  "/services",
  "/charges",
  "/partners",
  "/expenses",
  "/requests",
  "/tasks",
  "/files",
  "/users",
  "/audit",
  "/settings",
  "/",
];

async function signIn(page: Page, email: string) {
  fs.rmSync(CODE_FILE, { force: true });
  const sent = await page.request.post("/api/auth/code", { data: { email }, headers: { origin: ORIGIN } });
  expect(sent.ok()).toBe(true);
  const read = () => (fs.existsSync(CODE_FILE) ? fs.readFileSync(CODE_FILE, "utf8").trim() : "");
  await expect.poll(read).toMatch(/^\d{6}$/);
  const ok = await page.request.post("/api/auth/verify", { data: { email, code: read() }, headers: { origin: ORIGIN } });
  expect(ok.ok()).toBe(true);
}

/** Client-side navigation, as a nav click does it. */
async function navigate(page: Page, path: string) {
  await page.evaluate((p) => {
    history.pushState({}, "", p);
    dispatchEvent(new PopStateEvent("popstate"));
  }, path);
}

/** Names of the CSS animations on the page section's first block and the active nav marker. */
const entry = (page: Page) =>
  page.evaluate(() => {
    const main = document.querySelector("main.content");
    const first = main?.firstElementChild;
    return {
      enter: main?.classList.contains("enter") ?? false,
      first: first ? getComputedStyle(first).animationName : "none",
    };
  });

test("every page plays its entry animation, also when its data arrives late", async ({ page }, info) => {
  await signIn(page, visAdminEmail(info.project.name));
  await page.goto("/");
  await page.waitForLoadState("networkidle");
  // Production latency: data lands after the route has rendered.
  await page.route("**/api/**", async (route) => {
    await new Promise((r) => setTimeout(r, 250));
    await route.continue();
  });
  for (const path of PAGES) {
    await navigate(page, path);
    await page.waitForLoadState("networkidle");
    await page.waitForTimeout(300);
    expect(await entry(page), path).toEqual({ enter: true, first: "rise" });
  }
});
