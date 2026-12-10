import fs from "node:fs";
import zlib from "node:zlib";
import { expect, test, type Page } from "@playwright/test";
import { CODE_FILE, overlayAdminEmail } from "./paths.mjs";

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

test("a toast raised inside an open dialog shows above the dialog", async ({ page }, info) => {
  await signIn(page, overlayAdminEmail(info.project.name));
  await page.goto("/expenses");
  await page.locator("#splash").waitFor({ state: "detached" });
  await page.getByRole("button", { name: "Yeni gider" }).first().click();
  const dialog = page.locator("dialog[open]");
  await expect(dialog).toBeVisible();
  // Empty form: the dialog stays open and explains why in a toast.
  await dialog.getByRole("button", { name: "Gideri kaydet" }).click();
  const toast = page.getByRole("status").filter({ hasText: "Gideri yazın" });
  await expect(toast).toBeVisible();
  await expect(dialog).toBeVisible();
  // Nothing (dialog, backdrop) covers the toast: a pixel inside its padding has the toast's own
  // colour (--frame, #183126), not a dimmed, blurred mix. Hit-testing cannot tell, since a modal
  // dialog makes the rest of the page inert.
  await toast.evaluate((el) => Promise.all(el.getAnimations().map((a) => a.finished)));
  const box = (await toast.boundingBox())!;
  const png = await page.screenshot({ clip: { x: Math.round(box.x + 6), y: Math.round(box.y + box.height / 2), width: 1, height: 1 } });
  const [r, g, b] = pixel(png);
  expect(Math.abs(r - 0x18) + Math.abs(g - 0x31) + Math.abs(b - 0x26), `${r},${g},${b}`).toBeLessThan(12);
});

test("the splash draws the logo in the centre, then slides it left as the wordmark appears", async ({ page }) => {
  await page.goto("/login", { waitUntil: "domcontentloaded" });
  const at = (ms: number) =>
    page.evaluate((t) => {
      const sp = document.getElementById("splash");
      if (!sp) return null;
      for (const a of document.getAnimations()) {
        a.pause();
        a.currentTime = t;
      }
      const r = sp.querySelector("svg")!.getBoundingClientRect();
      const w = sp.querySelector(".w")!.getBoundingClientRect();
      return { logo: r.left + r.width / 2, word: w.right, mid: innerWidth / 2 };
    }, ms);
  const start = await at(0);
  expect(start, "splash still on screen").not.toBeNull();
  expect(Math.abs(start!.logo - start!.mid)).toBeLessThan(2);
  const end = await at(3000);
  expect(end!.logo).toBeLessThan(end!.mid - 30);
  // The whole group ends centred: as much room left of the logo as right of the word.
  const left = end!.logo - 20; // logo is 40 px wide
  expect(Math.abs(left - (innerWidthOf(end!) - end!.word))).toBeLessThan(24);
});

const innerWidthOf = (p: { mid: number }) => p.mid * 2;

/** RGB of a 1x1 PNG (8-bit RGB or RGBA, one scanline). */
function pixel(png: Buffer): [number, number, number] {
  const idat: Buffer[] = [];
  for (let i = 8; i < png.length; ) {
    const len = png.readUInt32BE(i);
    if (png.toString("ascii", i + 4, i + 8) === "IDAT") idat.push(png.subarray(i + 8, i + 8 + len));
    i += 12 + len;
  }
  const raw = zlib.inflateSync(Buffer.concat(idat)); // [filter, r, g, b, (a)]
  return [raw[1], raw[2], raw[3]];
}
