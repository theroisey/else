import fs from "node:fs";
import { expect, test, type Page } from "@playwright/test";
import { contrastFailures } from "./contrast";
import { todayHeading } from "./greeting";
import { CODE_FILE, adminEmail } from "./paths.mjs";

async function noCspViolations(page: Page) {
  await page.addInitScript(() => {
    (window as unknown as { __csp: string[] }).__csp = [];
    document.addEventListener("securitypolicyviolation", (e) => {
      (window as unknown as { __csp: string[] }).__csp.push(`${e.violatedDirective} ${e.blockedURI}`);
    });
  });
  return async () => page.evaluate(() => (window as unknown as { __csp: string[] }).__csp);
}

async function settle(page: Page) {
  await expect(page.locator("#splash")).toHaveCount(0, { timeout: 5000 });
  await page.evaluate(() => document.fonts.ready);
  // Let entry animations finish so opacity is final.
  await page.waitForTimeout(1800);
}

async function setTheme(page: Page, theme: "light" | "dark") {
  await page.evaluate((t) => (document.documentElement.dataset.theme = t), theme);
  await page.waitForTimeout(450);
}

test("admin signs in with an email code, sees the shell and switches theme", async ({ page }, info) => {
  const violations = await noCspViolations(page);
  const consoleErrors: string[] = [];
  page.on("console", (m) => m.type() === "error" && consoleErrors.push(m.text()));

  await page.goto("/");
  await expect(page).toHaveURL(/\/login$/);
  await settle(page);
  for (const theme of ["light", "dark"] as const) {
    await setTheme(page, theme);
    expect(await contrastFailures(page), `login ${theme}`).toEqual([]);
  }
  await setTheme(page, "light");

  fs.rmSync(CODE_FILE, { force: true });
  await page.getByLabel("E-posta").fill(adminEmail(info.project.name));
  await page.getByRole("button", { name: "Kod gönder" }).click();
  await expect(page.getByRole("heading", { name: "Kodu girin" })).toBeVisible();
  // The dev mailer may create the file before it writes the code: wait for six digits.
  const read = () => (fs.existsSync(CODE_FILE) ? fs.readFileSync(CODE_FILE, "utf8").trim() : "");
  await expect.poll(read).toMatch(/^\d{6}$/);
  const code = read();
  expect(code).toMatch(/^\d{6}$/);

  // A wrong code shows only the generic message.
  const wrong = String((Number(code) + 1) % 1_000_000).padStart(6, "0");
  for (let i = 0; i < 6; i++) await page.getByLabel(`${i + 1}. hane`).fill(wrong[i]);
  await page.getByRole("button", { name: "Giriş yap" }).click();
  await expect(page.getByRole("alert")).toHaveText("Kod hatalı veya süresi doldu.");

  for (let i = 0; i < 6; i++) await page.getByLabel(`${i + 1}. hane`).fill(code[i]);
  await page.getByRole("button", { name: "Giriş yap" }).click();

  await expect(page).toHaveURL(/\/$/);
  const isMobile = (page.viewportSize()?.width ?? 1440) < 1060;
  if (isMobile) {
    await expect(page.locator(".bnav").getByRole("button", { name: "Bugün" })).toBeVisible();
    await expect(page.locator(".top .mbrand .bname")).toHaveText("ELSE");
  } else {
    await expect(page.locator(".side").getByRole("button", { name: "Bugün" })).toHaveAttribute("aria-current", "page");
    await expect(page.locator(".side .bname")).toHaveText("ELSE");
  }
  await expect(page.getByRole("heading", { level: 1, name: todayHeading("Ayşe") })).toBeVisible();
  await settle(page);
  for (const theme of ["light", "dark"] as const) {
    await setTheme(page, theme);
    expect(await contrastFailures(page), `shell ${theme}`).toEqual([]);
  }
  await setTheme(page, "light");

  await page.goto("/settings");
  await page.getByRole("radio", { name: "Koyu" }).check();
  await expect(page.locator("html")).toHaveAttribute("data-theme", "dark");
  await page.reload();
  await expect(page.locator("html")).toHaveAttribute("data-theme", "dark");
  await page.getByRole("radio", { name: "Açık" }).check();
  await expect(page.locator("html")).toHaveAttribute("data-theme", "light");

  expect(await violations()).toEqual([]);
  // 401 (signed-out /api/me) and 422 (the deliberate wrong code) are expected network errors.
  expect(consoleErrors.filter((e) => !/status of (401|422)/.test(e))).toEqual([]);
});

test("page-enter animation does not replay on re-render", async ({ page }) => {
  await page.goto("/login");
  await settle(page);
  // Theme change restyles the login page; entry animations (not colour transitions) must not restart.
  await setTheme(page, "dark");
  const running = await page.evaluate(() => document.getAnimations().filter((a) => a instanceof CSSAnimation && a.playState === "running").length);
  expect(running).toBe(0);
});
