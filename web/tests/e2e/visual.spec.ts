import { randomUUID } from "node:crypto";
import fs from "node:fs";
import { expect, test, type Page } from "@playwright/test";
import { contrastFailures } from "./contrast";
import { CODE_FILE, visAdminEmail } from "./paths.mjs";

const ORIGIN = "http://127.0.0.1:18090";

/** Every admin nav page. */
const PAGES = [
  "/",
  "/clients",
  "/services",
  "/charges",
  "/partners",
  "/expenses",
  "/requests",
  "/tasks",
  "/files",
  "/users",
  "/audit",
  "/settings",
];

async function signIn(page: Page, email: string) {
  fs.rmSync(CODE_FILE, { force: true });
  const sent = await page.request.post("/api/auth/code", { data: { email }, headers: { origin: ORIGIN } });
  expect(sent.ok()).toBe(true);
  const read = () => (fs.existsSync(CODE_FILE) ? fs.readFileSync(CODE_FILE, "utf8").trim() : "");
  await expect.poll(read).toMatch(/^\d{6}$/);
  const ok = await page.request.post("/api/auth/verify", { data: { email, code: read() }, headers: { origin: ORIGIN } });
  expect(ok.ok()).toBe(true);
}

async function setLocale(page: Page, locale: string) {
  const me = await (await page.request.get("/api/me")).json();
  const res = await page.request.patch("/api/me", { data: { locale }, headers: { origin: ORIGIN, "x-csrf": me.csrf } });
  expect(res.ok(), `PATCH /api/me: ${res.status()}`).toBe(true);
}

async function apiWrite(page: Page, path: string, data: object) {
  const me = await (await page.request.get("/api/me")).json();
  const res = await page.request.post(path, {
    data: { request_id: randomUUID(), ...data },
    headers: { origin: ORIGIN, "x-csrf": me.csrf },
  });
  expect(res.ok(), `POST ${path}: ${res.status()} ${res.ok() ? "" : await res.text()}`).toBe(true);
  return res.json();
}

/** The spec's own synthetic data, so every page has rows to lay out even when it runs alone.
 *  Returns the text each seeded page must show. */
async function seed(page: Page, project: string) {
  const me = await (await page.request.get("/api/me")).json();
  const today = new Date().toISOString().slice(0, 10);
  const names = {
    client: `Vega Görsel Ltd ${project}`,
    service: `Görsel bakım ${project}`,
    charge: `Görsel borç ${project}`,
    expense: `Görsel gider ${project}`,
    request: `Görsel talep ${project}`,
    task: `Görsel görev ${project}`,
  };
  const client = await apiWrite(page, "/api/clients", { name: names.client });
  await apiWrite(page, "/api/services", {
    client_id: client.id,
    name: names.service,
    frequency: "monthly",
    start_date: `${today.slice(0, 8)}01`,
    amount: 250000,
    currency: "TRY",
  });
  const charge = await apiWrite(page, "/api/charges", {
    client_id: client.id,
    description: names.charge,
    amount: 1234567,
    currency: "EUR",
    due_date: "2020-01-15",
  });
  await apiWrite(page, `/api/charges/${charge.id}/payments`, { paid_on: today, amount: 34567 });
  await apiWrite(page, "/api/expenses", {
    title: names.expense,
    category: "Yazılım",
    client_id: client.id,
    amount: 99900,
    currency: "USD",
    expense_date: today,
    paid: false,
  });
  await apiWrite(page, "/api/requests", {
    client_id: client.id,
    target: "dev",
    title: names.request,
    type: "change",
    priority: "urgent",
    description: "Uzun bir açıklama satırı, sayfa düzenini sınamak için yazıldı.",
  });
  await apiWrite(page, "/api/tasks", { title: names.task, assignee_id: me.id, client_id: client.id, due_date: "2020-02-01" });
  return {
    clientId: client.id as string,
    expect: {
      "/clients": names.client,
      "/services": names.service,
      "/charges": names.charge,
      "/expenses": names.expense,
      "/requests": names.request,
      "/tasks": names.task,
    } as Record<string, string>,
  };
}

async function settle(page: Page) {
  await expect(page.locator("#splash")).toHaveCount(0, { timeout: 5000 });
  await expect(page.locator("h1").first()).toBeVisible();
  await page.evaluate(() => document.fonts.ready);
  await page.waitForTimeout(900);
}

/** Elements wider than the viewport, or the page itself scrolling sideways. */
async function overflow(page: Page) {
  return page.evaluate(() => {
    const out: string[] = [];
    const root = document.documentElement;
    if (root.scrollWidth > root.clientWidth + 1) out.push(`page ${root.scrollWidth} > ${root.clientWidth}`);
    for (const el of document.querySelectorAll("main *")) {
      const r = el.getBoundingClientRect();
      if (r.width && r.right > root.clientWidth + 1 && getComputedStyle(el).position !== "fixed") {
        let clipped = false;
        for (let p = el.parentElement; p && p !== document.body; p = p.parentElement) {
          const o = getComputedStyle(p).overflowX;
          if (o === "auto" || o === "scroll" || o === "hidden") clipped = true;
        }
        if (!clipped)
          out.push(
            `${el.tagName.toLowerCase()}.${el.className} "${(el.textContent ?? "").trim().slice(0, 30)}" right ${Math.round(r.right)}`,
          );
      }
    }
    return out.slice(0, 5);
  });
}

/** Under 640 px every stacked table cell with content carries its column label; a cell
 *  that holds only buttons is an action cell and stays unlabeled, as in the demo. */
async function unlabeledCells(page: Page) {
  return page.evaluate(() =>
    [...document.querySelectorAll("table.stack tbody td")]
      .filter((td) => {
        const squash = (x: string | null) => (x ?? "").replace(/\s+/g, "");
        const text = squash(td.textContent);
        const actions = [...td.querySelectorAll("button, a")].map((b) => squash(b.textContent)).join("");
        return text && text !== actions && !td.getAttribute("data-l");
      })
      .map((td) => (td.textContent ?? "").trim().slice(0, 30))
      .slice(0, 5),
  );
}

test("every page fits, stacks on mobile and keeps contrast in tr and de", async ({ page }, info) => {
  test.setTimeout(240_000);
  const project = info.project.name;
  await signIn(page, visAdminEmail(project));
  const seeded = await seed(page, project);
  const pages = [...PAGES, `/clients/${seeded.clientId}`];
  for (const locale of ["tr", "de"]) {
    await setLocale(page, locale);
    for (const path of pages) {
      await page.goto(path);
      await settle(page);
      const shown = seeded.expect[path];
      if (shown) await expect(page.getByText(shown).first(), `${locale} ${path} seeded row`).toBeVisible();
      expect(await overflow(page), `${locale} ${path} overflow`).toEqual([]);
      if (project === "mobile") expect(await unlabeledCells(page), `${locale} ${path} data-l`).toEqual([]);
      if (locale === "tr") {
        for (const theme of ["light", "dark"] as const) {
          await page.evaluate((t) => (document.documentElement.dataset.theme = t), theme);
          await page.waitForTimeout(450);
          expect(await contrastFailures(page), `${path} ${theme}`).toEqual([]);
        }
        await page.evaluate(() => (document.documentElement.dataset.theme = "light"));
      }
    }
  }
  await setLocale(page, "tr");
});
