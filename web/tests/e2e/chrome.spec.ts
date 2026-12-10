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
    const bg = await page.evaluate(() => getComputedStyle(document.querySelector(".top")!).backgroundColor);
    // Fully opaque: no alpha channel below 1 (rgba(..., a) or color(srgb ... / a)).
    expect(bg, bg).not.toMatch(/rgba\(|\/\s*0?\.\d/);
    // Safari 26 on iPhone tints the status-bar strip only from a fixed bar at the top edge.
    const bar = await page.evaluate(() => {
      const top = document.querySelector(".top")!;
      const r = top.getBoundingClientRect();
      return { position: getComputedStyle(top).position, top: r.top, width: r.width, vw: innerWidth };
    });
    expect(bar).toEqual({ position: "fixed", top: 0, width: bar.vw, vw: bar.vw });
    // On iPhone the status-bar strip above the viewport still shows scrolled content; the header's
    // own background reaches up over it.
    const cover = await page.evaluate(() => {
      const top = document.querySelector(".top")!;
      const st = getComputedStyle(top, "::before");
      return {
        content: st.content,
        position: st.position,
        bottom: st.bottom,
        height: parseFloat(st.height),
        bg: st.backgroundColor,
        own: getComputedStyle(top).backgroundColor,
      };
    });
    expect(cover.content).not.toBe("none");
    expect(cover.position).toBe("absolute");
    expect(cover.height).toBeGreaterThanOrEqual(100);
    expect(cover.bg).toBe(cover.own);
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
