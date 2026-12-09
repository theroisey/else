import type { Locale } from "../api/client";
import { de } from "./de";
import { en } from "./en";
import { fr } from "./fr";
import { ro } from "./ro";
import { tr, type Key } from "./tr";

export type { Key };

/** One dictionary per locale (spec §2). tr is the source; the others are typed against it. */
export const DICTS: Record<Locale, Record<Key, string>> = { tr, en, ro, de, fr };
const INTL: Record<Locale, string> = { tr: "tr-TR", en: "en-GB", ro: "ro-RO", de: "de-DE", fr: "fr-FR" };

let current: Locale = "tr";

/** Called by `App` with the signed-in user's own locale (also during view-as). */
export function setLocale(l: Locale) {
  current = DICTS[l] ? l : "tr";
  if (typeof document !== "undefined") document.documentElement.lang = current;
}
export const getLocale = () => current;
/** The first browser language that Else speaks, else tr. */
export function browserLocale(): Locale {
  const langs = typeof navigator === "undefined" ? [] : (navigator.languages ?? [navigator.language]);
  for (const l of langs) {
    const base = (l ?? "").slice(0, 2).toLowerCase() as Locale;
    if (base in DICTS) return base;
  }
  return "tr";
}
/** BCP 47 tag for `Intl`. */
export const intlLocale = () => INTL[current];

/** The text for `key` in the active locale, with `{name}` placeholders filled from `vars`. */
export function t(key: Key, vars?: Record<string, string | number>): string {
  let s: string = DICTS[current][key] ?? tr[key];
  if (s.includes("|")) s = pluralForm(s, Number(vars?.n));
  return vars ? s.replace(/\{(\w+)\}/g, (m, k: string) => (k in vars ? String(vars[k]) : m)) : s;
}

/** Plural values are `one:…|few:…|other:…`, chosen by `Intl.PluralRules` on `n`; `other` is the fallback. */
function pluralForm(s: string, n: number): string {
  const forms = new Map(s.split("|").map((f) => [f.slice(0, f.indexOf(":")), f.slice(f.indexOf(":") + 1)]));
  return forms.get(new Intl.PluralRules(intlLocale()).select(n)) ?? forms.get("other") ?? s;
}

/** Message for an API error code, or the generic one. */
export function errorText(code: string): string {
  const k = `err.${code}`;
  return k in tr ? t(k as Key) : t("err.internal");
}
