import { tr, type Key } from "./tr";

export type { Key };

/** Message for an API error code, or the generic one. */
export function errorText(code: string): string {
  return (tr as Record<string, string>)[`err.${code}`] ?? tr["err.internal"];
}

// Plan 5 adds en, ro, de and fr; until then every locale falls back to Turkish.
export function t(key: Key): string {
  return tr[key];
}
