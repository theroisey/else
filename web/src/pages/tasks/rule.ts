import type { RuleFields } from "../../api/work";
import { getLocale, t } from "../../i18n";

/** Weekday names Monday to Sunday (ISO 1–7), from the `cal.days` list that starts on Sunday. */
export function weekdayNames(): string[] {
  const d = t("cal.days").split(",");
  return [...d.slice(1), d[0]];
}

/** Turkish case suffix for a day of the month: "1’i", "26’sı". */
// prettier-ignore
const TR_SUFFIX = ["i", "si", "ü", "ü", "i", "sı", "si", "i", "u", "u", "i", "si", "ü", "ü", "i", "sı", "si", "i", "u", "si", "i", "si", "ü", "ü", "i", "sı", "si", "i", "u", "u", "i"]; // i18n-data: Turkish grammar

/** A day of the month as the active locale writes it after "on the". */
function day(d: number): string {
  switch (getLocale()) {
    case "tr":
      return `${d}’${TR_SUFFIX[d - 1] ?? ""}`;
    case "en": {
      const s = d % 100 >= 11 && d % 100 <= 13 ? "th" : (["th", "st", "nd", "rd"][d % 10] ?? "th");
      return `${d}${s}`;
    }
    case "de":
      return `${d}.`;
    case "fr":
      return d === 1 ? "1er" : String(d);
    default:
      return String(d);
  }
}

/** Weekday inside a sentence: lower case except in English and German. */
function weekday(n: number): string {
  const w = weekdayNames()[n - 1] ?? "";
  return ["en", "de"].includes(getLocale()) ? w : w.toLocaleLowerCase(getLocale());
}

/** The demo's rule wording: "Her pazartesi", "Her ayın 1’i". */
export function ruleLabel(r: RuleFields): string {
  const n = r.interval;
  switch (r.freq) {
    case "daily":
      return n === 1 ? t("rule.daily") : t("rule.nDays", { n });
    case "weekly": {
      const w = weekday(r.weekday ?? 1);
      return n === 1 ? t("rule.weekly", { w }) : t("rule.nWeeks", { n, w });
    }
    case "monthly": {
      const d = day(r.monthday ?? 1);
      return n === 1 ? t("rule.monthly", { d }) : t("rule.nMonths", { n, d });
    }
  }
}
