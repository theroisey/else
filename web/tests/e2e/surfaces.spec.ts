import fs from "node:fs";
import { randomUUID } from "node:crypto";
import { expect, test, type Page } from "@playwright/test";
import { contrastFailures } from "./contrast";
import { todayHeading } from "./greeting";
import { CODE_FILE, surfAdminEmail, surfClientEmail, surfPartnerEmail } from "./paths.mjs";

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

async function apiWrite(page: Page, path: string, data: object) {
  const me = await (await page.request.get("/api/me")).json();
  const res = await page.request.post(path, {
    data: { request_id: randomUUID(), ...data },
    headers: { origin: ORIGIN, "x-csrf": me.csrf },
  });
  expect(res.ok(), `POST ${path}: ${res.status()}`).toBe(true);
  return res.json();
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

async function pick(page: Page, label: string, option: string) {
  const button = page.getByRole("dialog").getByRole("button", { name: label, exact: true });
  await button.scrollIntoViewIfNeeded();
  await expect(async () => {
    if ((await page.getByRole("listbox").count()) === 0) await button.click();
    await page.getByRole("option", { name: option }).click({ timeout: 1000 });
  }).toPass({ timeout: 10_000 });
}

async function invite(page: Page, name: string, email: string, role: "Ortak" | "Müşteri", client?: string) {
  await page.getByRole("button", { name: "Davet et" }).click();
  const dlg = page.getByRole("dialog");
  await dlg.getByLabel("Ad soyad").fill(name);
  await dlg.getByLabel("E-posta").fill(email);
  await dlg.getByRole("radio", { name: role }).check();
  if (client) await pick(page, "Müşteri", client);
  await dlg.getByRole("button", { name: "Davet gönder" }).click();
  await expect(page.getByRole("dialog")).toHaveCount(0);
  await expect(page.getByRole("row", { name: new RegExp(name) })).toBeVisible();
}

test("today, search, users, view-as and audit", async ({ page, browser }, info) => {
  test.setTimeout(150_000);
  const project = info.project.name;
  const clientName = `Nova Tekstil ${project}`;
  const partnerName = `Tuna Ortak ${project}`;
  const clientUser = `Mina Müşteri ${project}`;
  await signIn(page, surfAdminEmail(project));
  const client = (await apiWrite(page, "/api/clients", { name: clientName })) as { id: string };
  await apiWrite(page, "/api/charges", {
    client_id: client.id,
    description: "Dil denemesi",
    amount: 123450,
    currency: "EUR",
    due_date: "2099-01-01",
  });

  // 1. The admin invites a partner and a client user through the Users page.
  await page.goto("/users");
  await expect(page.getByRole("heading", { level: 1, name: "Kullanıcılar" })).toBeVisible();
  await invite(page, partnerName, surfPartnerEmail(project), "Ortak");
  await invite(page, clientUser, surfClientEmail(project), "Müşteri", clientName);
  await contrastBothThemes(page, "users");

  // 2. Today, the audit log and settings.
  await page.goto("/");
  await expect(page.getByRole("heading", { level: 1, name: todayHeading("Ebru") })).toBeVisible();
  await expect(page.locator(".kpi").filter({ hasText: "Müşterilerden alınacak" })).toBeVisible();
  await contrastBothThemes(page, "today admin");
  await page.goto("/audit");
  await expect(page.getByText(`Kullanıcı davet edildi · ${partnerName}`)).toBeVisible();
  await contrastBothThemes(page, "audit");
  await page.goto("/settings");
  await expect(page.getByRole("heading", { name: "Profil" })).toBeVisible();
  await contrastBothThemes(page, "settings");

  // 3. ⌘K search finds the new client and opens it.
  await page.keyboard.press("ControlOrMeta+k");
  await page.getByPlaceholder("Unvan, talep numarası ya da görev").fill(clientName);
  await page.locator(".sres button").filter({ hasText: clientName }).click();
  await expect(page.getByRole("heading", { level: 1, name: clientName })).toBeVisible();
  await page.getByRole("tab", { name: "Kullanıcılar" }).click();
  await expect(page.getByText(clientUser)).toBeVisible();
  await page.getByRole("tab", { name: "Geçmiş" }).click();
  await expect(page.getByText(`Müşteri eklendi · ${clientName}`)).toBeVisible();

  // 4. View as the partner, then leave the preview.
  await page.goto("/users");
  await page
    .getByRole("row", { name: new RegExp(partnerName) })
    .getByRole("button", { name: "Gözünden gör" })
    .click();
  await expect(page.locator(".viewas")).toContainText(`${partnerName} olarak görüntülüyorsunuz · salt okunur`);
  await expect(page.getByRole("heading", { level: 1, name: todayHeading("Tuna") })).toBeVisible();
  await expect(page.getByRole("button", { name: "Talep", exact: true })).toHaveCount(0);
  await page.getByRole("button", { name: "Önizlemeden çık" }).click();
  await expect(page.locator(".viewas")).toHaveCount(0);

  // 5. The partner and the client user sign in and land on Today.
  for (const [email, heading, what] of [
    [surfPartnerEmail(project), todayHeading("Tuna"), "today partner"],
    [surfClientEmail(project), /^Hoş geldiniz, Mina$/, "today client"],
  ] as const) {
    const ctx = await browser.newContext({ viewport: page.viewportSize() ?? undefined });
    const other = await ctx.newPage();
    await signIn(other, email);
    await other.goto("/");
    await expect(other.getByRole("heading", { level: 1, name: heading })).toBeVisible();
    await contrastBothThemes(other, what);
    await ctx.close();
  }

  // 6. The admin switches the language to English in Settings, then back to Turkish.
  const chooseLanguage = async (label: string, option: string) => {
    const button = page.getByRole("button", { name: label, exact: true });
    await expect(async () => {
      if ((await page.getByRole("listbox").count()) === 0) await button.click();
      await page.getByRole("option", { name: option }).click({ timeout: 1000 });
    }).toPass({ timeout: 10_000 });
  };
  await page.goto("/settings");
  await chooseLanguage("Dil", "English");
  await expect(page.getByRole("heading", { name: "Profile" })).toBeVisible();
  await expect(page.getByRole("button", { name: "Today", exact: true }).filter({ visible: true }).first()).toBeVisible();
  await page.goto("/");
  await expect(page.getByRole("heading", { level: 1 })).toHaveText(/^Good (morning|afternoon|evening), Ebru/);
  await page.goto(`/clients/${client.id}`);
  await expect(page.locator(".kpi").filter({ hasText: "Open balance" })).toContainText("€1,234.50");
  await page.goto("/settings");
  await chooseLanguage("Language", "Türkçe");
  await expect(page.getByRole("heading", { name: "Profil" })).toBeVisible();
});
