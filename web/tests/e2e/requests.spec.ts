import fs from "node:fs";
import { randomUUID } from "node:crypto";
import { expect, test, type Page } from "@playwright/test";
import { contrastFailures } from "./contrast";
import { CODE_FILE, reqAdminEmail, reqClientEmail, reqPartnerEmail } from "./paths.mjs";

const ORIGIN = "http://127.0.0.1:18090";
// A 1×1 PNG header: enough for the server's content sniffing.
const PNG = Buffer.from("89504e470d0a1a0a0000000d49484452000000010000000108060000001f15c489", "hex");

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

async function apiWrite(page: Page, path: string, data: object) {
  const me = await (await page.request.get("/api/me")).json();
  const res = await page.request.post(path, { data: { request_id: randomUUID(), ...data }, headers: { origin: ORIGIN, "x-csrf": me.csrf } });
  expect(res.ok(), `POST ${path}: ${res.status()}`).toBe(true);
  return res.json();
}

async function watchCsp(page: Page) {
  await page.addInitScript(() => {
    (window as unknown as { __csp: string[] }).__csp = [];
    document.addEventListener("securitypolicyviolation", (e) => {
      (window as unknown as { __csp: string[] }).__csp.push(`${e.violatedDirective} ${e.blockedURI}`);
    });
  });
}
const cspOf = (page: Page) => page.evaluate(() => (window as unknown as { __csp: string[] }).__csp);

async function contrastBothThemes(page: Page, what: string) {
  await expect(page.locator("#splash")).toHaveCount(0, { timeout: 5000 });
  await page.evaluate(() => document.fonts.ready);
  await page.waitForTimeout(1800);
  for (const theme of ["light", "dark"] as const) {
    await page.evaluate((t) => (document.documentElement.dataset.theme = t), theme);
    await page.waitForTimeout(450);
    expect(await contrastFailures(page), `${what} ${theme}`).toEqual([]);
  }
  await page.evaluate(() => (document.documentElement.dataset.theme = "light"));
}

const status = (page: Page) => page.locator(".meta .ch .bd");

test("request open, delivery, revision and approval", async ({ page, browser }, info) => {
  test.setTimeout(150_000);
  const project = info.project.name;
  const adminName = `Ezgi Talep ${project}`;
  await watchCsp(page);
  await signIn(page, reqAdminEmail(project));

  // Setup through the API: a client, a partner on a monthly service and a client user.
  const partner = await apiWrite(page, "/api/users", { name: `Can Ortak ${project}`, email: reqPartnerEmail(project), role: "partner" });
  const client = await apiWrite(page, "/api/clients", { name: `Nova Yapı ${project}` });
  const now = new Date();
  const start = `${now.getFullYear()}-${String(now.getMonth() + 1).padStart(2, "0")}-01`;
  await apiWrite(page, "/api/services", {
    client_id: client.id,
    name: "Web sitesi bakımı",
    frequency: "monthly",
    start_date: start,
    amount: 100000,
    currency: "EUR",
    partner_id: partner.id,
    partner_share: 30000,
  });
  await apiWrite(page, "/api/users", { name: `Nil Müşteri ${project}`, email: reqClientEmail(project), role: "client", client_id: client.id });

  // 1. The client opens a request with a PNG.
  const clientCtx = await browser.newContext({ viewport: page.viewportSize() ?? undefined });
  const cpage = await clientCtx.newPage();
  await watchCsp(cpage);
  await signIn(cpage, reqClientEmail(project));
  await cpage.goto("/requests");
  await cpage.getByRole("button", { name: "Yeni talep" }).click();
  const dlg = cpage.getByRole("dialog");
  await expect(dlg.getByLabel(`Ortak · Can Ortak ${project}`)).toBeVisible();
  await dlg.getByLabel("Başlık").fill("İletişim formu çalışmıyor");
  await dlg.getByLabel("Açıklama").fill("Gönder tuşu bir şey yapmıyor.");
  await dlg.getByLabel("Dosya ekle").setInputFiles({ name: "ekran.png", mimeType: "image/png", buffer: PNG });
  await expect(dlg.getByText("ekran.png")).toBeVisible();
  await dlg.getByRole("button", { name: "Talebi gönder" }).click();
  await expect(cpage).toHaveURL(/\/requests\/[^/]+$/);
  const path = new URL(cpage.url()).pathname;
  await expect(cpage.getByRole("heading", { level: 1, name: "İletişim formu çalışmıyor" })).toBeVisible();
  await expect(cpage.locator(".ph p")).toContainText(/#1\d{3}/);
  await expect(cpage.locator(".thread .file").filter({ hasText: "ekran.png" })).toBeVisible();
  await expect(status(cpage)).toHaveText("Yeni");

  // 2. The admin assigns themself and delivers.
  await page.goto(path);
  // Any scroll closes an open list, so scroll first and retry the open if a late scroll closed it.
  const assignee = page.getByRole("button", { name: "Atanan", exact: true });
  await assignee.scrollIntoViewIfNeeded();
  await expect(async () => {
    if ((await page.getByRole("listbox").count()) === 0) await assignee.click();
    await page.getByRole("option", { name: adminName }).click({ timeout: 1000 });
  }).toPass({ timeout: 10_000 });
  await expect(status(page)).toHaveText("Çalışılıyor");
  const deliver = async (note: string) => {
    await page.locator(".meta").getByRole("button", { name: "Teslim et" }).click();
    await page.getByRole("dialog").getByLabel("Teslim açıklaması").fill(note);
    await page.getByRole("dialog").getByRole("button", { name: "Teslim et" }).click();
    await expect(status(page)).toHaveText("Onay bekliyor");
  };
  await deliver("Form düzeltildi, test edebilirsiniz.");

  // 3. The client asks for a revision; the admin delivers again; the client approves.
  await cpage.reload();
  await cpage.locator(".dlv").getByRole("button", { name: "Revizyon iste" }).click();
  await cpage.getByRole("dialog").getByLabel("Neyin değişmesi gerekiyor?").fill("Mobilde hâlâ çalışmıyor.");
  await cpage.getByRole("dialog").getByRole("button", { name: "Revizyon iste" }).click();
  await expect(status(cpage)).toHaveText("Çalışılıyor");
  await expect(cpage.locator(".dlv").first()).toContainText("Revizyon istendi");
  await page.reload();
  await deliver("Mobil de düzeldi.");
  await cpage.reload();
  await contrastBothThemes(cpage, "request");
  await cpage.locator(".dlv").last().getByRole("button", { name: "Onayla" }).click();
  await expect(status(cpage)).toHaveText("Tamamlandı");
  await expect(cpage.getByText("Bu talep kapandı. Yeni bir konu için yeni talep açabilirsiniz.")).toBeVisible();

  // 4. The client's files page lists the PNG; the download is an attachment.
  await cpage.goto("/files");
  const link = cpage.getByRole("link", { name: /ekran\.png/ });
  await expect(link).toBeVisible();
  const res = await cpage.request.get((await link.getAttribute("href"))!);
  expect(res.ok()).toBe(true);
  expect(res.headers()["content-disposition"]).toMatch(/^attachment;/);
  expect(res.headers()["x-content-type-options"]).toBe("nosniff");

  await cpage.goto("/requests");
  await cpage.getByRole("tab", { name: /Tamamlanan/ }).click();
  await expect(cpage.getByText("İletişim formu çalışmıyor")).toBeVisible();
  await contrastBothThemes(cpage, "requests");
  await page.goto("/requests");
  await contrastBothThemes(page, "admin requests");

  expect(await cspOf(page)).toEqual([]);
  expect(await cspOf(cpage)).toEqual([]);
  await clientCtx.close();
});
