import fs from "node:fs";
import { randomUUID } from "node:crypto";
import { expect, test, type Page } from "@playwright/test";
import { CODE_FILE, workAdminEmail, workPartnerEmail } from "./paths.mjs";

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
  const res = await page.request.post(path, { data: { request_id: randomUUID(), ...data }, headers: { origin: ORIGIN, "x-csrf": me.csrf } });
  expect(res.ok(), `POST ${path}: ${res.status()}`).toBe(true);
  return res.json();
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

test("tasks, reminders and recurring tasks", async ({ page, browser }, info) => {
  test.setTimeout(120_000);
  const project = info.project.name;
  const partnerName = `Oya Ortak ${project}`;
  await signIn(page, workAdminEmail(project));
  await apiWrite(page, "/api/users", { name: partnerName, email: workPartnerEmail(project), role: "partner" });

  // 1. The admin creates a task for the partner in group E2E.
  await page.goto("/tasks");
  await page.getByRole("button", { name: "Yeni görev" }).click();
  const dlg = page.getByRole("dialog");
  await dlg.getByLabel("Görev", { exact: true }).fill(`Rapor hazırla ${project}`);
  await pick(page, "Kime", partnerName);
  await dlg.getByLabel("Grup").fill(`E2E ${project}`);
  await dlg.getByRole("button", { name: "Görevi ekle" }).click();
  await expect(page.getByRole("heading", { name: `E2E ${project} 1 açık` })).toBeVisible();

  // 2. The admin adds a weekly Monday recurring task.
  await page.getByRole("tab", { name: "Tekrarlayan" }).click();
  await page.getByRole("button", { name: "Tekrarlayan görev" }).click();
  await dlg.getByLabel("Görev", { exact: true }).fill(`Yedekleri kontrol et ${project}`);
  await dlg.getByRole("radio", { name: "Her hafta" }).check();
  await dlg.getByRole("button", { name: "Ekle" }).click();
  const row = page.getByRole("row", { name: new RegExp(`Yedekleri kontrol et ${project}`) });
  await expect(row.getByText("Her pazartesi")).toBeVisible();

  // 3. The partner ticks the task and adds a reminder.
  const ctx = await browser.newContext({ viewport: page.viewportSize() ?? undefined });
  const ppage = await ctx.newPage();
  await signIn(ppage, workPartnerEmail(project));
  await ppage.goto("/tasks");
  await expect(ppage.getByRole("heading", { name: `E2E ${project} 1 açık` })).toBeVisible();
  await expect(ppage.locator("#splash")).toHaveCount(0, { timeout: 5000 });
  // The box is controlled by the server's answer, so click and wait for the count instead of check().
  await ppage.getByRole("checkbox", { name: "Tamamlandı" }).first().click();
  await expect(ppage.getByRole("heading", { name: `E2E ${project} 0 açık` })).toBeVisible();
  await ppage.getByRole("tab", { name: "Hatırlatıcılar" }).click();
  await expect(ppage).toHaveURL(/\?t=rem$/);
  await ppage.getByRole("button", { name: "Hatırlatıcı" }).click();
  await ppage.getByRole("dialog").getByLabel("Ne hatırlatılsın?").fill(`Müşteriyi ara ${project}`);
  await ppage.getByRole("dialog").getByRole("button", { name: "Ekle" }).click();
  await expect(ppage.getByText(`Müşteriyi ara ${project}`)).toBeVisible();
  await ctx.close();
});
