import type { RuleFields } from "../../api/work";

/** ISO weekday 1–7. */
export const WEEKDAYS = ["pazartesi", "salı", "çarşamba", "perşembe", "cuma", "cumartesi", "pazar"];

/** Turkish case suffix for a day of the month: "1’i", "26’sı". */
const SUFFIX = [
  "’i",
  "’si",
  "’ü",
  "’ü",
  "’i",
  "’sı",
  "’si",
  "’i",
  "’u",
  "’u",
  "’i",
  "’si",
  "’ü",
  "’ü",
  "’i",
  "’sı",
  "’si",
  "’i",
  "’u",
  "’si",
  "’i",
  "’si",
  "’ü",
  "’ü",
  "’i",
  "’sı",
  "’si",
  "’i",
  "’u",
  "’u",
  "’i",
];

const day = (d: number) => `${d}${SUFFIX[d - 1] ?? ""}`;

/** The demo's rule wording: "Her pazartesi", "Her ayın 1’i". */
export function ruleLabel(r: RuleFields): string {
  const n = r.interval;
  switch (r.freq) {
    case "daily":
      return n === 1 ? "Her gün" : `Her ${n} günde bir`;
    case "weekly": {
      const w = WEEKDAYS[(r.weekday ?? 1) - 1];
      return n === 1 ? `Her ${w}` : `${n} haftada bir ${w}`;
    }
    case "monthly":
      return n === 1 ? `Her ayın ${day(r.monthday ?? 1)}` : `${n} ayda bir, ayın ${day(r.monthday ?? 1)}`;
  }
}
