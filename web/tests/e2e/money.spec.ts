import fs from "node:fs";
import { randomUUID } from "node:crypto";
import { expect, test, type Page } from "@playwright/test";
import { contrastFailures } from "./contrast";
import { CODE_FILE, clientEmail, moneyAdminEmail, partnerEmail } from "./paths.mjs";

const ORIGIN = "http://127.0.0.1:18090";

async function signIn(page: Page, email: string) {
  fs.rmSync(CODE_FILE, { force: true });
  const sent = await page.request.post("/api/auth/code", { data: { email }, headers: { origin: ORIGIN } });
  expect(sent.ok()).toBe(true);
  // The dev mailer may create the file before it writes the code: wait for six digits.
  const read = () => (fs.existsSync(CODE_FILE) ? fs.readFileSync(CODE_FILE, "utf8").trim() : "");
  await expect.poll(read).toMatch(/^\d{6}$/);
  const code = read();
  const ok = await page.request.post("/api/auth/verify", { data: { email, code }, headers: { origin: ORIGIN } });
  expect(ok.ok()).toBe(true);
}

/** A write through the API as the signed-in admin (setup and view-as only). */
async function apiWrite(page: Page, method: "POST" | "DELETE", path: string, data?: object) {
  const me = await (await page.request.get("/api/me")).json();
  const res = await page.request.fetch(path, { method, data, headers: { origin: ORIGIN, "x-csrf": me.csrf } });
  expect(res.ok(), `${method} ${path}: ${res.status()}`).toBe(true);
  return res.json().catch(() => null);
}

async function settle(page: Page) {
  await expect(page.locator("#splash")).toHaveCount(0, { timeout: 5000 });
  await page.evaluate(() => document.fonts.ready);
  await page.waitForTimeout(1800);
}

async function contrastBothThemes(page: Page, what: string) {
  await settle(page);
  for (const theme of ["light", "dark"] as const) {
    await page.evaluate((t) => (document.documentElement.dataset.theme = t), theme);
    await page.waitForTimeout(450);
    expect(await contrastFailures(page), `${what} ${theme}`).toEqual([]);
  }
  await page.evaluate(() => (document.documentElement.dataset.theme = "light"));
}

function iso(d: Date) {
  return `${d.getFullYear()}-${String(d.getMonth() + 1).padStart(2, "0")}-${String(d.getDate()).padStart(2, "0")}`;
}

async function pick(page: Page, label: string, option: string) {
  const button = page.getByRole("dialog").getByRole("button", { name: label, exact: true });
  // Any scroll closes an open list, so scroll first and let the scroll event pass before opening.
  await button.scrollIntoViewIfNeeded();
  await expect(async () => {
    if ((await page.getByRole("listbox").count()) === 0) await button.click();
    await page.getByRole("option", { name: option }).click({ timeout: 1000 });
  }).toPass({ timeout: 10_000 });
}

test("money flows across admin, partner and client", async ({ page }, info) => {
  test.setTimeout(120_000);
  const project = info.project.name;
  await page.addInitScript(() => {
    (window as unknown as { __csp: string[] }).__csp = [];
    document.addEventListener("securitypolicyviolation", (e) => {
      (window as unknown as { __csp: string[] }).__csp.push(`${e.violatedDirective} ${e.blockedURI}`);
    });
  });
  await signIn(page, moneyAdminEmail(project));
  const partnerName = `Selin Ortak ${project}`;
  const partner = await apiWrite(page, "POST", "/api/users", {
    request_id: randomUUID(),
    name: partnerName,
    email: partnerEmail(project),
    role: "partner",
  });

  // 1. A client and a monthly service with the partner (30 %) from two months ago: three charges.
  const clientName = `Lumen Kozmetik ${project}`;
  await page.goto("/clients");
  await page.getByRole("button", { name: "Yeni müşteri" }).click();
  await page.getByLabel("Ticari unvan").fill(clientName);
  await page.getByRole("button", { name: "Müşteriyi ekle" }).click();
  await expect(page).toHaveURL(/\/clients\/[^/]+$/);
  const clientId = page.url().split("/").pop()!;
  await expect(page.getByRole("heading", { level: 1, name: clientName })).toBeVisible();

  await page.getByRole("tab", { name: "Hizmetler" }).click();
  await page.getByRole("button", { name: "Hizmet ekle" }).click();
  const dialog = page.getByRole("dialog");
  await dialog.getByLabel("Hizmet adı").fill("Reklam danışmanlığı");
  await dialog.getByLabel("Tutar", { exact: true }).fill("1000");
  const now = new Date();
  await dialog.getByLabel("Başlangıç").fill(iso(new Date(now.getFullYear(), now.getMonth() - 2, 1)));
  await pick(page, "Ortak", partnerName);
  await dialog.getByLabel("Ortağın payı").fill("300");
  await dialog.getByRole("button", { name: "Hizmeti oluştur" }).click();
  await expect(page.getByRole("dialog")).toHaveCount(0);

  await page.getByRole("tab", { name: "Borç ve ödemeler" }).click();
  const rows = page.locator("table tbody tr");
  await expect(rows).toHaveCount(3);

  // 2. Pay one charge in full and another partly.
  const payButtons = page.locator("table").getByRole("button", { name: "Ödeme gir" });
  await payButtons.first().click();
  await expect(page.getByRole("dialog").getByLabel("Tutar (EUR)")).toHaveValue("1000,00");
  await page.getByRole("dialog").getByRole("button", { name: "Ödemeyi kaydet" }).click();
  await expect(rows.filter({ hasText: "Ödendi" })).toHaveCount(1);
  await payButtons.first().click();
  await page.getByRole("dialog").getByLabel("Tutar (EUR)").fill("400");
  await page.getByRole("dialog").getByRole("button", { name: "Ödemeyi kaydet" }).click();
  await expect(rows.filter({ hasText: "€400,00 ödendi" })).toHaveCount(1);
  await expect(rows.filter({ hasText: "€400,00 ödendi" })).toContainText(/Kısmen ödendi|gün gecikti/);

  // 3. Refund part of the full payment with a reason; net paid drops to €900.
  await rows.filter({ hasText: "Ödendi" }).filter({ hasNotText: "€400,00 ödendi" }).click();
  await page.getByRole("dialog").getByRole("button", { name: "İade" }).click();
  await page.getByRole("dialog").getByLabel("İade tutarı").fill("100");
  await page.getByRole("dialog").getByLabel("Sebep").fill("Fazla tahsilat");
  await page.getByRole("dialog").getByRole("button", { name: "İadeyi kaydet" }).click();
  await expect(rows.filter({ hasText: "€900,00 ödendi" })).toHaveCount(1);

  // 4. Partner balance: 30 % of 900 + 30 % of 400 = €390; one ledger line per payment and refund.
  await page.goto("/partners");
  await page.getByRole("row", { name: new RegExp(partnerName) }).click();
  await expect(page).toHaveURL(new RegExp(`/partners/${partner.id}$`));
  const balance = page.locator(".kpi").filter({ hasText: "Bakiye · EUR" });
  await expect(balance).toContainText("€390,00");
  await expect(balance).toContainText("Roisey borçlu");
  const ledger = page.locator(".card").filter({ hasText: "Hesap hareketleri" }).locator("tbody tr");
  await expect(ledger).toHaveCount(3);
  await contrastBothThemes(page, "partner");

  // 5. Roisey pays the whole balance: the account is even.
  await page.getByRole("button", { name: "Hesap ödemesi" }).click();
  await page.getByRole("dialog").getByLabel("Tutar", { exact: true }).fill("390");
  await page.getByRole("dialog").getByRole("button", { name: "Kaydet" }).click();
  await expect(balance).toContainText("Hesap denk");
  await expect(ledger).toHaveCount(4);

  await page.goto("/charges");
  await expect(page.getByRole("heading", { level: 1, name: "Borç ve ödemeler" })).toBeVisible();
  await contrastBothThemes(page, "charges");

  // 6. View as the client user: open balance, no partner data, no pay button.
  const client = await apiWrite(page, "POST", "/api/users", {
    request_id: randomUUID(),
    name: `Mert Müşteri ${project}`,
    email: clientEmail(project),
    role: "client",
    client_id: clientId,
  });
  await apiWrite(page, "POST", "/api/view-as", { user_id: client.id });
  await page.goto("/charges");
  await expect(page.getByRole("heading", { level: 1, name: "Ödemeler" })).toBeVisible();
  await expect(page.locator(".kpi").filter({ hasText: "Açık bakiye" })).toContainText("€1.700,00");
  const text = await page.locator("main").innerText();
  expect(text).not.toContain(partnerName);
  expect(text).not.toMatch(/Ortak|payı/);
  await expect(page.getByRole("button", { name: "Ödeme gir" })).toHaveCount(0);
  await page.getByRole("button", { name: "Önizlemeden çık" }).click();
  await expect(page.locator(".viewas")).toHaveCount(0);

  expect(await page.evaluate(() => (window as unknown as { __csp: string[] }).__csp)).toEqual([]);
});
