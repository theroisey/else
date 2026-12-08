import { tr, type Key } from "./tr";

// Plan 5 adds en, ro, de and fr; until then every locale falls back to Turkish.
export function t(key: Key): string {
  return tr[key];
}
