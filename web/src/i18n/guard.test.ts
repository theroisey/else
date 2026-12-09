import fs from "node:fs";
import path from "node:path";
import { describe, expect, it } from "vitest";

const SRC = path.resolve(process.cwd(), "src");
/** Files not yet moved to dictionaries; Tasks 3 and 4 empty this list. */
const PENDING: string[] = [];

/** Turkish letters, or one of these Turkish UI words, inside a string literal or JSX text. */
const TURKISH =
  /[çğıöşüÇĞİÖŞÜ]|\b(Kaydet|Ekle|Talep|Talepler|Kapat|Tamam|Yeni|Kalan|Tutar|Durum|Hizmet|Hizmetler|Vade|Ortak|Ortaklar|Kim|Rol|Aktif|Dosya|Tarih|Grup|Kategori|Tema|Dil|Profil|Davet|Mesaj|Yok|Tekrar|Sistem|Kazanç|Bakiye|Gider|Giderler|Ayarlar|Oturum|Borcu|ekle|kaydet|gir|yok|Gönder|Onayla|Sil|Geri|Seç|Hepsi|Bekleyen|Pasif|Arşivle)\b/;

function files(dir: string): string[] {
  return fs.readdirSync(dir, { withFileTypes: true }).flatMap((e) => {
    const p = path.join(dir, e.name);
    if (e.isDirectory()) return e.name === "i18n" ? [] : files(p);
    return /\.(ts|tsx)$/.test(e.name) && !/\.test\./.test(e.name) && e.name !== "test-utils.tsx" ? [p] : [];
  });
}

/** String literals and JSX text in `src`, with comments removed. */
function literalsSource(src: string): string {
  // A line marked `// i18n-data` holds stored values, not UI text.
  return src
    .split("\n")
    .map((l) => (l.includes("i18n-data") ? "" : l))
    .join("\n")
    .replace(/\/\*[\s\S]*?\*\//g, "")
    .replace(/(^|[^:"'`])\/\/.*$/gm, "$1");
}

export function literals(src: string): string[] {
  const code = literalsSource(src);
  const out: string[] = [];
  for (const m of code.matchAll(/"((?:[^"\\\n]|\\.)*)"|'((?:[^'\\\n]|\\.)*)'|`((?:[^`\\]|\\.)*)`|[>}]([^<>{}]+)</g)) {
    const s = m[1] ?? m[2] ?? m[3] ?? m[4] ?? "";
    if (s.trim()) out.push(s);
  }
  return out;
}

/** Words that stay as written in every locale. */
const BRAND = /^(ROISEY|ELSE|Roisey|Else|PDF|EUR|TRY|RON|USD|GBP)$/;

/** In TSX: JSX text and literal UI attributes, whatever the language. */
export function uiText(src: string): string[] {
  const code = literalsSource(src);
  const out: string[] = [];
  for (const m of code.matchAll(/(?<!=)[>}]([^<>{}]*)<(?![A-Z]\w*[,>]|\{)/g)) {
    const s = m[1].trim();
    if (/\p{L}{2}/u.test(s) && !/[=;()&|]|\b(export|function|const|return|import|type|extends)\b/.test(s) && !BRAND.test(s)) out.push(s);
  }
  // Capitalised words picked by a ternary or fallback inside JSX: `? "Pause" :`, `: "Resume"}`, `|| "None"`.
  for (const m of code.matchAll(/(?:[?:]|\|\||\?\?)\s*"(\p{Lu}\p{Ll}[^"]*)"\s*(?=[:})])/gu)) {
    if (!BRAND.test(m[1])) out.push(m[1]);
  }
  for (const m of code.matchAll(/\b(?:label|title|hint|placeholder|sub|empty|aria-label|alt|data-l)=\{?"([^"]*\p{L}{2}[^"]*)"/gu)) {
    if (!BRAND.test(m[1])) out.push(m[1]);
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

  it("finds UI text in any language", () => {
    expect(uiText('<b>Revizyon iste</b><X label="Not" />{n} paid<i>{t("k")}</i><b>ELSE</b>')).toEqual(["Revizyon iste", "paid", "Not"]);
    expect(uiText('<b>{on ? "Durdur" : t("x")}</b><i>{x || "Hiçbiri"}</i>{a ? "ok" : "da"}')).toEqual(["Durdur", "Hiçbiri"]);
  });

  it("no JSX text or literal UI attribute in TSX", () => {
    const found: string[] = [];
    for (const f of files(SRC).filter((f) => f.endsWith(".tsx"))) {
      for (const s of uiText(fs.readFileSync(f, "utf8"))) found.push(`${path.relative(SRC, f)}: ${s.slice(0, 60)}`);
    }
    expect(found).toEqual([]);
  });
});
