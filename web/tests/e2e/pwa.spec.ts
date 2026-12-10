import { expect, test } from "@playwright/test";

test("the app is installable: manifest, icons and head tags", async ({ page, request }) => {
  const res = await request.get("/app.webmanifest");
  expect(res.status()).toBe(200);
  expect(res.headers()["content-type"]).toContain("manifest+json");
  const manifest = await res.json();
  expect(manifest).toMatchObject({ name: "Roisey Else", start_url: "/", scope: "/", display: "standalone" });
  const sizes = manifest.icons.map((i: { sizes: string }) => i.sizes);
  expect(sizes).toEqual(expect.arrayContaining(["192x192", "512x512"]));

  await page.goto("/login");
  const head = await page.evaluate(() =>
    [...document.querySelectorAll("link[rel~=icon], link[rel=apple-touch-icon], link[rel=manifest]")].map((l) => l.getAttribute("href")!),
  );
  expect(head).toContain("/app.webmanifest");
  expect(await page.locator('meta[name="theme-color"]').count()).toBe(2);
  const icons = [...head.filter((h) => h.endsWith(".png")), ...manifest.icons.map((i: { src: string }) => i.src)];
  expect(icons.length).toBeGreaterThanOrEqual(7);
  for (const src of icons) {
    const r = await request.get(src);
    expect(r.status(), src).toBe(200);
    expect(r.headers()["content-type"], src).toBe("image/png");
  }
});

test("the app does not zoom on phones", async ({ page }) => {
  await page.goto("/login");
  const viewport = (await page.locator('meta[name="viewport"]').getAttribute("content")) ?? "";
  expect(viewport).toContain("maximum-scale=1");
  expect(viewport).toContain("user-scalable=no");
  expect(viewport).toContain("viewport-fit=cover");
  // iOS Safari ignores user-scalable=no but honours touch-action for pinch and double-tap.
  expect(await page.evaluate(() => getComputedStyle(document.documentElement).touchAction)).toBe("pan-x pan-y");
  // WebKit's own pinch gesture is cancelled too.
  const cancelled = await page.evaluate(() => {
    const e = new Event("gesturestart", { cancelable: true });
    document.dispatchEvent(e);
    return e.defaultPrevented;
  });
  expect(cancelled).toBe(true);
});
