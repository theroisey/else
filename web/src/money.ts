import { getLocale, intlLocale } from "./i18n";
/**
 * Money in the UI: integer minor units only. Parsing and formatting use string and
 * BigInt arithmetic, never floating-point division (spec §6.1).
 */

export type Total = { currency: string; amount: number };

/** Minor-unit exponents; mirrors the `currencies` table. */
export const EXPONENT: Record<string, number> = { EUR: 2, USD: 2, TRY: 2, GBP: 2, JPY: 0, KWD: 3 };
export const SELECTABLE = ["EUR", "USD", "TRY", "GBP"] as const;

export const exponentOf = (currency: string) => EXPONENT[currency] ?? 2;

/**
 * Parses a typed amount into minor units, or `null` when it is not a positive amount.
 * With a comma, `.` groups thousands and `,` is the decimal mark (Turkish style).
 * Without a comma, `.` groups thousands only in strict 3-digit groups (`1.234.567`);
 * otherwise it is the decimal mark (`1234.5`).
 */
export function parseMinor(input: string, exponent: number): bigint | null {
  let s = input.replace(/\s/g, "");
  // English writes 1,234.50: swap the separators so the parser below always reads 1.234,50.
  if (decimalSep() === ".") s = s.replace(/[.,]/g, (c) => (c === "." ? "," : "."));
  if (!s) return null;
  let whole: string;
  let frac = "";
  if (s.includes(",")) {
    const parts = s.split(",");
    if (parts.length !== 2) return null;
    if (!/^\d{1,3}(\.\d{3})*$|^\d+$/.test(parts[0])) return null;
    whole = parts[0].replace(/\./g, "");
    frac = parts[1];
  } else if (/^\d{1,3}(\.\d{3})+$/.test(s)) {
    whole = s.replace(/\./g, "");
  } else {
    const parts = s.split(".");
    if (parts.length > 2) return null;
    [whole, frac = ""] = parts;
  }
  s = whole;
  if (!/^\d+$/.test(s) || !/^\d*$/.test(frac) || frac.length > exponent) return null;
  const minor = BigInt(s) * 10n ** BigInt(exponent) + BigInt(frac.padEnd(exponent, "0") || "0");
  if (minor <= 0n || minor > BigInt(Number.MAX_SAFE_INTEGER)) return null;
  return minor;
}

/** An optional amount such as a partner share: empty or zero is 0, otherwise `parseMinor`. */
export function parseShare(input: string, exponent: number): bigint | null {
  const digits = input.replace(/[\s.,]/g, "");
  if (!digits || /^0+$/.test(digits)) return 0n;
  return parseMinor(input, exponent);
}

function decimal(minor: number | bigint, exponent: number): { sign: string; whole: string; frac: string } {
  const m = BigInt(minor);
  const abs = m < 0n ? -m : m;
  const base = 10n ** BigInt(exponent);
  return {
    sign: m < 0n ? "-" : "",
    whole: (abs / base).toString(),
    frac: (abs % base).toString().padStart(exponent, "0"),
  };
}

/** The decimal separator users type in the active locale. */
export const decimalSep = () => (getLocale() === "en" ? "." : ",");

/** `€1.234,56` style (in the active locale), exact for every exponent. */
export function formatMinor(minor: number | bigint, currency: string, exponent = exponentOf(currency)): string {
  const d = decimal(minor, exponent);
  const exact = `${d.sign}${d.whole}${exponent ? "." + d.frac : ""}`;
  const fmt = new Intl.NumberFormat(intlLocale(), {
    style: "currency",
    currency,
    minimumFractionDigits: exponent,
    maximumFractionDigits: exponent,
  });
  // A numeric string keeps full precision (Intl.NumberFormat v3).
  return fmt.format(exact as unknown as number);
}

/** Minor units as an editable amount, e.g. `6000,00`. */
export function toInput(minor: number | bigint, exponent: number): string {
  const d = decimal(minor, exponent);
  return `${d.sign}${d.whole}${exponent ? decimalSep() + d.frac : ""}`;
}

/** Sums per currency; never across currencies. */
export function sumByCurrency<T>(rows: T[], pick: (row: T) => [string, number]): Total[] {
  const map = new Map<string, number>();
  for (const r of rows) {
    const [c, a] = pick(r);
    if (a) map.set(c, (map.get(c) ?? 0) + a);
  }
  return [...map.entries()]
    .filter(([, a]) => a !== 0)
    .sort(([a], [b]) => a.localeCompare(b))
    .map(([currency, amount]) => ({ currency, amount }));
}
