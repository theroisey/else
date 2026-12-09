import fs from "node:fs";
import path from "node:path";
import { describe, expect, it } from "vitest";

const SRC = path.resolve(process.cwd(), "src");
/** Files not yet moved to dictionaries; Tasks 3 and 4 empty this list. */
const PENDING: string[] = [
  "api/money.ts",
  "api/requests.ts",
  "api/work.ts",
  "pages/charges/ChargeDialog.tsx",
  "pages/charges/ChargesPage.tsx",
  "pages/charges/ChargesTable.tsx",
  "pages/charges/ClientChargesTab.tsx",
  "pages/charges/NewChargeDialog.tsx",
  "pages/charges/PayDialog.tsx",
  "pages/charges/RefundDialog.tsx",
  "pages/clients/ClientPage.tsx",
  "pages/clients/ClientsPage.tsx",
  "pages/expenses/ExpensesPage.tsx",
  "pages/expenses/NewExpenseDialog.tsx",
  "pages/files/FilesPage.tsx",
  "pages/files/FilesTable.tsx",
  "pages/partners/MoveDialog.tsx",
  "pages/partners/PartnerPage.tsx",
  "pages/partners/PartnerView.tsx",
  "pages/partners/PartnersPage.tsx",
  "pages/requests/DeliverDialog.tsx",
  "pages/requests/NewRequestDialog.tsx",
  "pages/requests/RequestPage.tsx",
  "pages/requests/RequestsPage.tsx",
  "pages/requests/ReviseDialog.tsx",
  "pages/requests/Thread.tsx",
  "pages/requests/TransferDialog.tsx",
  "pages/requests/labels.tsx",
  "pages/services/NewServiceDialog.tsx",
  "pages/services/ServiceDialog.tsx",
  "pages/services/ServicesPage.tsx",
  "pages/services/ServicesTable.tsx",
  "pages/tasks/ClientTasksTab.tsx",
  "pages/tasks/NewRecurringDialog.tsx",
  "pages/tasks/NewReminderDialog.tsx",
  "pages/tasks/NewTaskDialog.tsx",
  "pages/tasks/RecurringTable.tsx",
  "pages/tasks/ReminderRows.tsx",
  "pages/tasks/TaskRows.tsx",
  "pages/tasks/TasksPage.tsx",
  "pages/tasks/fields.tsx",
  "pages/tasks/rule.ts",
  "ui/FilePicker.tsx",
];

/** Turkish letters, or one of these Turkish UI words, inside a string literal or JSX text. */
const TURKISH =
  /[çğıöşüÇĞİÖŞÜ]|\b(Kaydet|Ekle|Talep|Talepler|Kapat|Tamam|Yeni|Kalan|Tutar|Durum|Hizmet|Hizmetler|Vade|Ortak|Ortaklar|Kim|Rol|Aktif|Dosya|Tarih|Grup|Kategori|Tema|Dil|Profil|Davet|Mesaj|Yok|Tekrar|Sistem|Kazanç|Bakiye|Gider|Giderler|Ayarlar|Oturum)\b/;

function files(dir: string): string[] {
  return fs.readdirSync(dir, { withFileTypes: true }).flatMap((e) => {
    const p = path.join(dir, e.name);
    if (e.isDirectory()) return e.name === "i18n" ? [] : files(p);
    return /\.(ts|tsx)$/.test(e.name) && !/\.test\./.test(e.name) && e.name !== "test-utils.tsx" ? [p] : [];
  });
}

/** String literals and JSX text in `src`, with comments removed. */
export function literals(src: string): string[] {
  const code = src.replace(/\/\*[\s\S]*?\*\//g, "").replace(/(^|[^:"'`])\/\/.*$/gm, "$1");
  const out: string[] = [];
  for (const m of code.matchAll(/"((?:[^"\\\n]|\\.)*)"|'((?:[^'\\\n]|\\.)*)'|`((?:[^`\\]|\\.)*)`|>([^<>{}]+)</g)) {
    const s = m[1] ?? m[2] ?? m[3] ?? m[4] ?? "";
    if (s.trim()) out.push(s);
  }
  return out;
}

describe("i18n guard", () => {
  it("finds Turkish text", () => {
    expect(literals('const a = "Kaydet"; // Kapat\n<b>Görev</b>').filter((s) => TURKISH.test(s))).toEqual(["Kaydet", "Görev"]);
  });

  it("no UI text outside the dictionaries", () => {
    const found: string[] = [];
    for (const f of files(SRC)) {
      const rel = path.relative(SRC, f);
      if (PENDING.includes(rel)) continue;
      for (const s of literals(fs.readFileSync(f, "utf8"))) if (TURKISH.test(s)) found.push(`${rel}: ${s.trim().slice(0, 60)}`);
    }
    expect(found).toEqual([]);
  });
});
