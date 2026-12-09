import { afterEach, describe, expect, it } from "vitest";
import { DICTS, getLocale, setLocale, t, type Key } from ".";
import { tr } from "./tr";
import { formatMinor, parseMinor, toInput } from "../money";
import { dayName, fd, monthLabel } from "../pages/common";

afterEach(() => setLocale("tr"));

const holes = (s: string) => [...new Set([...s.matchAll(/\{(\w+)\}/g)].map((m) => m[1]))].sort();
/** Plural values are `cat:text|cat:text`; every form needs `other` and the source's placeholders. */
const forms = (s: string) => (s.includes("|") ? s.split("|").map((f) => f.slice(f.indexOf(":") + 1)) : [s]);

describe("i18n", () => {
  it("every locale has every key, the same placeholders and no empty value", () => {
    for (const [loc, dict] of Object.entries(DICTS)) {
      for (const key of Object.keys(tr) as Key[]) {
        const v = (dict as Record<string, string>)[key];
        expect(v, `${loc} ${key}`).toBeTruthy();
        for (const f of forms(v)) expect(holes(f), `${loc} ${key}`).toEqual(holes(tr[key]));
        if (v.includes("|")) expect(v, `${loc} ${key}`).toMatch(/(^|\|)other:/);
      }
      expect(Object.keys(dict).length, loc).toBe(Object.keys(tr).length);
    }
  });

  it("chooses plural forms by the locale's rules", () => {
    setLocale("en");
    expect(t("today.payments", { n: 1 })).toBe("1 payment");
    expect(t("today.payments", { n: 2 })).toBe("2 payments");
    setLocale("fr");
    expect(t("file.count", { n: 0 })).toBe("0 fichier");
    expect(t("file.count", { n: 3 })).toBe("3 fichiers");
    setLocale("de");
    expect(t("client.count", { n: 1 })).toBe("1 Kunde");
    setLocale("ro");
    expect(t("today.days", { n: 1 })).toBe("1 zi");
    expect(t("today.days", { n: 5 })).toBe("5 zile");
    expect(t("today.days", { n: 20 })).toBe("20 de zile");
    setLocale("tr");
    expect(t("today.payments", { n: 1 })).toBe("1 ödeme");
  });

  it("interpolates and switches", () => {
    expect(t("today.morning", { name: "Ayşe" })).toBe("Günaydın, Ayşe");
    setLocale("en");
    expect(getLocale()).toBe("en");
    expect(t("today.morning", { name: "Ayşe" })).toBe("Good morning, Ayşe");
    expect(document.documentElement.lang).toBe("en");
  });

  it("formats dates per locale", () => {
    expect(fd("2026-12-09")).toBe("9 Ara 2026");
    expect(monthLabel("2026-12")).toBe("Aralık 2026");
    expect(dayName("2026-12-09")).toBe("Çarşamba, 9 Aralık 2026");
    setLocale("en");
    expect(fd("2026-12-09")).toBe("9 Dec 2026");
    expect(dayName("2026-12-09")).toBe("Wednesday, 9 December 2026");
    setLocale("de");
    expect(monthLabel("2026-03")).toBe("März 2026");
  });

  it("formats and parses money per locale", () => {
    expect(formatMinor(123450, "EUR")).toBe("€1.234,50");
    expect(toInput(123450, 2)).toBe("1234,50");
    setLocale("en");
    expect(formatMinor(123450, "EUR")).toBe("€1,234.50");
    expect(toInput(123450, 2)).toBe("1234.50");
  });

  it("parseMinor_en", () => {
    expect(parseMinor("1.234,50", 2)).toBe(123450n);
    setLocale("en");
    expect(parseMinor("1,234.50", 2)).toBe(123450n);
    expect(parseMinor("1234.5", 2)).toBe(123450n);
    expect(parseMinor("1.234,50", 2)).toBeNull();
    // A lone comma is read as the decimal mark, as the Turkish form reads a lone point.
    expect(parseMinor("1,5", 2)).toBe(150n);
    expect(parseMinor("1,500", 2)).toBe(150000n);
  });
});
