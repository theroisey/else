# Else Rewrite — Plan 5b: Five Locales and Visual Pass Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Every screen in the five languages of spec §2 (tr, en, ro, de, fr), with locale-aware dates and money. A mobile and visual pass against the demo. This plan closes issue #9.

**Architecture:**
- **Dictionaries:** each locale is a dictionary file in `web/src/i18n/`.
  - `tr.ts` is the source and defines `Key`.
  - `en.ts`, `ro.ts`, `de.ts` and `fr.ts` are typed `Record<Key, string>`, so a missing key fails `tsc`.
- **`t(key, vars?)`:**
  - reads the active locale and fills `{name}` placeholders;
  - `setLocale` is called from `App` with the signed-in user's own `me.locale` (in view-as too: the admin reads in their own language);
  - `document.documentElement.lang` follows it.
- **Formatting:** dates, month and day names, and money use `Intl` with the active locale.
  - Money input parsing accepts the locale's decimal separator: `,` for tr, ro, de and fr; `.` for en.
- **Push:**
  - the payload gains `l` (the recipient's locale);
  - `sw.js` holds a five-language label table.
- **Login email:** already localized (`src/auth/mailer.rs`).

**Tech Stack:** Same as before. No i18n library.

**Spec:** `docs/superpowers/specs/2026-12-08-else-rewrite-design.md` (§2 five languages, §9 settings and mobile, §10 contrast, §15: the four non-TR locales are machine-assisted and reviewed by the owner). Design: `docs/design/demo.html`. Issue: #9.

## Global Constraints

- **Turkish copy:** stays byte-identical to today. Existing tests run in tr and must pass unchanged, except for edits that only swap a literal for `t(...)`.
- **No hard-coded UI text:** none is left outside `web/src/i18n/`, tests and `public/sw.js`. A guard test fails on any string literal or JSX text containing a Turkish letter (çğıöşüÇĞİÖŞÜ) in `web/src/**/*.{ts,tsx}`, excluding `i18n/` and `*.test.*`.
- **Placeholders:** use `{name}` syntax. Every locale carries the same placeholder set for a key; a test checks this.
- **Proper names:** brand names, currency codes, `ELSE` and `Roisey` are not translated.
- **Server error codes:** each has an `err.<code>` key in all five locales.
- **Translations:** the four non-TR translations are machine-assisted. The PR says so, and the owner reviews them (spec §15).

## Review Focus

1. **A missing or misspelt key renders as the raw key or `undefined`.** Expected: `tsc` fails on a missing key in any locale. Test: `typecheck` in CI, plus `every locale has every key and the same placeholders` (Task 1).
2. **An English user types `1,234.50`.** Expected: it parses as 123450 minor units, and `1.234,50` is refused in en. Test: `parseMinor_en` (Task 1).
3. **Long German or French strings overflow on a 390 px phone.** Expected: no horizontal scroll on any page. Test: `no horizontal overflow in de at 390px` (Task 6).
4. **Push in the recipient's language.** A partner with locale `de` gets `Neue Anfrage`. Test: `payload_carries_recipient_locale` (Task 5) and `sw.test` (Task 5).
5. **View-as.** The admin keeps their own language while viewing a user who has another one. Test: `view-as keeps the viewer's locale` (Task 1).

---

### Task 1: i18n core and formatting

**Files:**
- Modify `web/src/i18n/index.ts` and `tr.ts`; create `en.ts`, `ro.ts`, `de.ts` and `fr.ts`.
- Modify `web/src/money.ts`, `pages/common.tsx` (`MONTHS`, `fd`, `when`, `dayName`) and `App.tsx`.
- Tests: `web/src/i18n/i18n.test.ts`; extend `money.test`.

**Interfaces:**
- `t(key: Key, vars?: Record<string, string | number>): string`
- `setLocale(l: Locale)`, `getLocale(): Locale`, `intlLocale(): string` (tr-TR, en-GB, ro-RO, de-DE, fr-FR)
- `monthName(i)`, `monthShort(i)` and `dayName(iso)` from `pages/common.tsx`
- `formatMinor` and `parseMinor` follow `getLocale()`.

- [ ] **Step 1: Failing tests.**
  - Every locale has every key, the same placeholders, and no empty value.
  - `t("x", {n: 3})` interpolates.
  - `fd("2026-12-09")` gives `9 Ara 2026` in tr and `9 Dec 2026` in en.
  - `formatMinor(123450, "EUR")` gives `€1.234,50` in tr and `€1,234.50` in en.
  - `parseMinor_en`: `1,234.50` gives 123450, and `1.234,50` gives null in en.
  - View-as keeps the viewer's locale.
- [ ] **Step 2: Run** and expect FAIL. **Step 3: Implement.** **Step 4: Run** `npm run typecheck && npm test` and expect PASS. **Step 5: Commit** `feat(i18n): locale core, dictionaries and locale-aware formatting`.

### Tasks 2–4: Extract every string

Each task:
- moves the literals in its files to keys, named `area.name`, in `tr.ts`;
- adds the en, ro, de and fr values;
- extends the guard test's allow-list only by finishing its files.

The guard test (`i18n/guard.test.ts`) lands in Task 2 with a temporary list of files not yet done. Tasks 3 and 4 shrink that list, and Task 4 empties it.

- **Task 2: shell and screens.**
  - Files: shell (`nav`, `Shell`, `SearchDialog`), auth, `ui/*`, `pages/common`, `Settings`, `settings/`, `today/`, `users/`, `audit/`.
  - The `audit/labels.ts` map becomes `audit.<action>` keys.
  - Test: TodayPage and Users render in en (`Good morning, Ayşe`; `Invite`).
  - Commit: `feat(i18n): shell, today, users, audit and settings`.
- **Task 3: money.**
  - Files: `clients/`, `services/`, `charges/`, `partners/`, `expenses/`, and the `api/money.ts` labels.
  - Test: the charges page renders in de.
  - Commit: `feat(i18n): clients, services, charges, partners and expenses`.
- **Task 4: work.**
  - Files: `requests/`, `files/`, `tasks/` (`rule.ts` per locale: weekday names and ordinals), and the `api/requests.ts` and `api/work.ts` labels.
  - The guard list is now empty.
  - Test: the requests page and `ruleLabel` render in fr.
  - Commit: `feat(i18n): requests, files and tasks`.

Each task:
- [ ] **Step 1:** add the en render test and see it FAIL.
- [ ] **Step 2:** move the strings to keys.
- [ ] **Step 3:** run `npm run typecheck && npm test && npm run build` and expect PASS.
- [ ] **Step 4:** commit.

### Task 5: Push labels per locale

**Files:** `src/push.rs`, `tests/push.rs`, `web/public/sw.js`, `web/src/sw.test.ts`.

- [ ] **Step 1: Failing tests.**
  - Rust `payload_carries_recipient_locale`: the payload JSON has `"l": "<recipient locale>"`.
  - `sw.test`: `{"k":"created","n":7,"l":"de"}` shows `#7 · Neue Anfrage`. An unknown `l` falls back to tr.
- [ ] **Step 2: FAIL. Step 3: Implement.** Use the `users.locale` join in the drain query and a `LABELS[locale]` table in `sw.js`. **Step 4: PASS. Step 5: Commit** `feat(i18n): push labels in the recipient's language`.

### Task 6: Visual and mobile pass

**Files:** `web/tests/e2e/visual.spec.ts`, plus CSS and component fixes as found.

- [ ] **Step 1: Write the spec.** The `surf-admin` account (Plan 5a) visits every nav page at 1280 px and 390 px. Check each page:
  - no horizontal overflow: `scrollWidth <= clientWidth + 1`;
  - tables switch to card view under 640 px: `table.stack` cells show `data-l`;
  - contrast in both themes.
  Then repeat with the locale set to `de` (the longest strings).
- [ ] **Step 2: Run** and fix every failure.
- [ ] **Step 3: Compare by eye.** Compare screenshots of Today, Clients, the client page, Charges, Requests, Tasks and Users against the same pages of `docs/design/demo.html` (opened by Playwright as a file) at both widths. Fix layout differences, and record any kept on purpose as a ledger ruling.
- [ ] **Step 4: Run** the full e2e suite and expect it to pass. **Step 5: Commit** `fix(ui): mobile and visual pass against the demo`.

### Task 7: Language switch end to end

- [ ] **Step 1:** In `surfaces.spec.ts`, the admin switches Dil to English in Settings. Check that:
  - the nav shows `Today`;
  - the Today heading starts with `Good morning`;
  - money shows as `€1,234.50`.
  Then switch back to Türkçe. Remove the `Çeviriler hazırlanıyor.` hint.
- [ ] **Step 2: Run** e2e and expect PASS. **Step 3: Commit** `test(i18n): switch language end to end`.
