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
