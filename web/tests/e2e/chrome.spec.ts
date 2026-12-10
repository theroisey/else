import fs from "node:fs";
import { expect, test, type Page } from "@playwright/test";
import { CODE_FILE, chromeAdminEmail } from "./paths.mjs";

const ORIGIN = "http://127.0.0.1:18090";

async function signIn(page: Page, email: string) {
  fs.rmSync(CODE_FILE, { force: true });
  const sent = await page.request.post("/api/auth/code", { data: { email }, headers: { origin: ORIGIN } });
  expect(sent.ok()).toBe(true);
  const read = () => (fs.existsSync(CODE_FILE) ? fs.readFileSync(CODE_FILE, "utf8").trim() : "");
  await expect.poll(read).toMatch(/^\d{6}$/);
  const ok = await page.request.post("/api/auth/verify", { data: { email, code: read() }, headers: { origin: ORIGIN } });
  expect(ok.ok()).toBe(true);
}

test("a new page starts at its top, and the mobile header hides what scrolls under it", async ({ page }, info) => {
  const mobile = info.project.name === "mobile";
  await signIn(page, chromeAdminEmail(info.project.name));
  await page.goto("/settings");
  await page.locator("#splash").waitFor({ state: "detached" });
  await page.getByRole("heading", { name: "Görünüm" }).waitFor();
  // Make room to scroll on every viewport.
  await page.evaluate(() => (document.body.style.paddingBottom = "3000px"));
  await page.evaluate(() => window.scrollTo(0, 900));
  await expect.poll(() => page.evaluate(() => window.scrollY)).toBeGreaterThan(800);

  if (mobile) {
    // A floating frosted capsule: fixed, inset from the edges, fully rounded, blurred behind.
    const bar = await page.evaluate(() => {
      const top = document.querySelector(".top")!;
      const r = top.getBoundingClientRect();
      const st = getComputedStyle(top);
      return {
        position: st.position,
        top: r.top,
        left: r.left,
        right: innerWidth - r.right,
        radius: parseFloat(st.borderTopLeftRadius),
        height: r.height,
        blur: st.backdropFilter,
        cover: getComputedStyle(top, "::before").content,
      };
    });
    expect(bar.position).toBe("fixed");
    expect(bar.top).toBeGreaterThanOrEqual(6);
    expect(bar.left).toBeGreaterThanOrEqual(10);
    expect(bar.right).toBeGreaterThanOrEqual(10);
    expect(bar.radius).toBeGreaterThanOrEqual(bar.height / 2);
    expect(bar.blur).toContain("blur");
    expect(bar.cover, "no solid band over the status strip").toBe("none");
  }

  const nav = mobile ? page.locator(".bnav button") : page.locator(".side button.nav");
  await nav.filter({ hasText: "Talepler" }).first().click();
  await expect(page).toHaveURL(/\/requests$/);
  await expect.poll(() => page.evaluate(() => window.scrollY)).toBe(0);
  // At the top, the page starts below the header, not under it.
  const gap = await page.evaluate(
    () =>
      document.querySelector("main.content")!.getBoundingClientRect().top - document.querySelector(".top")!.getBoundingClientRect().bottom,
  );
  expect(gap).toBeGreaterThanOrEqual(0);
});
