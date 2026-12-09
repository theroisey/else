# Else Rewrite — Plan 5a: Surfaces Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** The remaining screens of spec §9, as drawn in the approved demo:
- the role-based Today screen;
- global search (⌘K);
- the audit view, also as the client page's Geçmiş tab;
- the Users page with invite, enable and disable, and view-as, also as the client page's Kullanıcılar tab;
- the Settings profile and language.

**Scope split:** Issue #9 is split in two.
- **5a (this plan):** the screens above. Refs #9.
- **5b:** the five locales (tr, en, ro, de, fr), the extraction of every hard-coded string, and the final one-to-one visual pass. Fixes #9.

The split is a ruling: more than 450 Turkish strings in 41 files make the locale work a plan of its own. The two parts share no interfaces.

**Architecture:**
- **New endpoints:** `GET /api/audit`, `GET /api/search` and a `name` field on `PATCH /api/me`.
- **Today** composes existing endpoints (`/api/charges`, `/api/payments`, `/api/partners`, `/api/account`, `/api/requests`, `/api/tasks`, `/api/reminders`); it needs no new API.
- **Users** uses the existing `/api/users`, `/api/users/{id}` and `/api/view-as`.

**Tech Stack:** Same as Plan 4. No new crates or npm packages.

**Spec:** `docs/superpowers/specs/2026-12-08-else-rewrite-design.md` (§4, §9, §10). Design: `docs/design/demo.html` (`P.today`, `doSearch`, `P.audit`, `auditTable`, `P.users`, `userTable`, `A.invite`, `P.settings`, the client page tabs `kisi` and `gecmis`). Issue: #9.

## Global Constraints

- **Visibility** is enforced in SQL with the existing `*_where` helpers, and every search result obeys it:
  - a client never gets clients or tasks;
  - a partner gets only their clients, those clients' requests and the tasks `tasks_where` allows.
- **Audit view:**
  - Admins only; every other role gets 404.
  - Rows are rendered from `action`, `entity` and `entity_id` and joined to the live records. Nothing new is stored, and the audit table keeps no free text (spec §9).
  - Each row shows the time, the actor (or "Sistem" when `actor_id` is NULL), the view-as user if there is one, and a sentence built from an action label and a subject.
- **Search:**
  - `q` is trimmed. Empty, or longer than 100 characters, returns `[]`.
  - Matching is case-insensitive `LIKE`, with `%`, `_` and `\` escaped.
  - A query of digits, or `#` followed by digits, also matches a request number exactly.
  - At most 8 results: clients first, then requests, then tasks, each part ordered by name, number or title.
- **View-as:**
  - The Users page offers "Gözünden gör" for every partner and client user who is not disabled. The demo offers it for every non-admin.
  - Starting it opens Today. "Önizlemeden çık" in the existing banner returns to Users.
- **Profile:** `PATCH /api/me {name}` trims the name to 1–100 characters (422 `name_required`) and audits `me.updated`.
- **Language:**
  - The Settings select saves `locale` (tr, en, ro, de, fr) through the existing `PATCH /api/me`.
  - Until 5b, the help text reads `Çeviriler hazırlanıyor.`
- **Copy** comes from the demo. Icons are Font Awesome free-solid only. Money is shown per currency and never summed across currencies. Tests use synthetic data only.

## Review Focus

1. **A partner or a client searches for another firm's name or request number.** Expected: no result from a client they do not see. Test: `search_obeys_visibility` (Task 2).
2. **Search input with `%`, `_` or a quote.** Expected: a literal match and no error. `"%"` matches only names that contain `%`. Test: `search_escapes_like` (Task 2).
3. **An audit row whose record was deleted or that has no client** (tasks are deleted on unassign; a login has no subject). Expected: the row still lists, with an empty subject; nothing is lost and nothing errors. Test: `audit_lists_rows_without_subject` (Task 1).
4. **View-as leaks a write button.** On Today, Users and the client tabs, no write control shows while view-as is active. Test: `today_in_view_as_has_no_write_buttons` (Task 4).
5. **Mixed currencies on Today.** Open balances in EUR and TRY show as two lines and are never added together. Test: `admin_today_kpis_per_currency` (Task 4).

---

## File Structure

**Backend**
- `src/routes/audit.rs` and `tests/audit_view.rs` (Task 1).
- `src/routes/search.rs` and `tests/search.rs` (Task 2).
- `src/routes/me.rs`, which adds `name` to PATCH, with `tests/users.rs` (Task 3).

**Frontend**
- `web/src/api/surfaces.ts`: `useAudit`, `useSearch`, `useUsers` and the shared types (Tasks 3–7).
- `web/src/pages/settings/ProfileCard.tsx` and the language select in `Settings.tsx` (Task 3).
- `web/src/pages/today/TodayPage.tsx` and `today.test.tsx` (Task 4).
- `web/src/shell/SearchDialog.tsx` with its Shell wiring and ⌘K (Task 5).
- `web/src/pages/users/{UsersPage,UserTable,InviteDialog}.tsx` and the client tab `kisi` (Task 6).
- `web/src/pages/audit/{AuditPage,AuditTable,labels}.tsx` and the client tab `gecmis` (Task 7).
- `web/tests/e2e/surfaces.spec.ts` (Task 8).

---

### Task 1: Audit view API

**Files:** Create `src/routes/audit.rs` and `tests/audit_view.rs`. Modify `src/routes/mod.rs` and `src/app.rs`.

**Interfaces:**
- `GET /api/audit?client_id=&before=<id>`:
  - Rows come newest first, 100 per page, ending before audit row id `before`.
  - Each row is `{id, at, actor_id, actor_name, view_as_name, action, entity, entity_id, subject, client_id, client_name}`.
  - `{"next": <last id> | null}` comes with `items`.
- `subject` is a short live label, or `null` when the record is gone or has none:
  - request: `#<number>`;
  - client: its name;
  - service: `<service name>`;
  - charge, payment and refund: `<service name or charge description> · <period or due date>`;
  - task, recurring task and reminder: the title or text;
  - user: the user's name;
  - expense: the title;
  - partner_move: the partner's name.
- `client_id` and `client_name` are resolved from the entity: request, client, service, charge, payment, refund, task, reminder, recurring task, file, expense, or a client user. `?client_id=` filters on them.

- [ ] **Step 1: Failing tests** `audit_lists_newest_first_with_subjects`, `audit_filters_by_client`, `audit_lists_rows_without_subject` and `audit_is_admin_only`:
  - A client and a partner get 404.
  - A system row has `actor_name` null.
  - A deleted task's row has `subject` null.
  - A `view_as.started` row carries `view_as_name`.
  - Paging with `before` returns the remaining rows.
- [ ] **Step 2: Run** `.superpowers/tools/cargo.sh "test --test audit_view"`. Expected: FAIL.
- [ ] **Step 3: Implement.** Use one SELECT with `LEFT JOIN`s and `CASE a.entity` sub-selects for subject and client. Use `audit_at` order plus `id DESC`.
- [ ] **Step 4: Run** the full Rust check. Expected: PASS.
- [ ] **Step 5: Commit** `feat(surfaces): audit view API` with `Refs #9`.

### Task 2: Search API

**Files:** Create `src/routes/search.rs` and `tests/search.rs`. Modify `src/routes/mod.rs` and `src/app.rs`.

**Interfaces:**
- `GET /api/search?q=` returns `[{kind: "client"|"request"|"task", id, title, sub}]`:
  - client: `sub = "Müşteri"`;
  - request: `id` is the request id, `title` the request title, and `sub` is `#<number> · <client name> · <status>` (the status code; the UI renders the label);
  - task: `sub = <assignee name>`.

- [ ] **Step 1: Failing tests:**
  - `search_obeys_visibility`:
    - Admin: clients A and B, requests and tasks all match.
    - Partner on A: only A's client, A's requests and the tasks `tasks_where` allows.
    - Client of A: only A's requests, and no clients or tasks.
    - `"#1001"` and `"1001"` match request 1001 for the roles that see it.
  - `search_escapes_like`: the queries `"%"`, `"_"` and `"'"` return 200 with literal matches only.
  - `search_caps_and_orders`: 12 matching clients return 8 results, clients first.
- [ ] **Step 2: Run** `.superpowers/tools/cargo.sh "test --test search"`. Expected: FAIL.
- [ ] **Step 3: Implement** with `LIKE :q ESCAPE '\'` and `lower()` on both sides. SQLite `lower` handles ASCII only, so also compare against `q` lowercased in Rust with `to_lowercase()`.
- [ ] **Step 4: Run** the full Rust check. Expected: PASS.
- [ ] **Step 5: Commit** `feat(surfaces): search API` with `Refs #9`.

### Task 3: Profile and language in Settings

**Files:** Modify `src/routes/me.rs`, `tests/users.rs`, `web/src/pages/Settings.tsx`. Create `web/src/pages/settings/ProfileCard.tsx`, and test in `web/src/pages/Settings.test.tsx`.

- [ ] **Step 1: Failing tests:**
  - Rust `me_updates_name`: `"  Ayşe Kaya "` is stored as `Ayşe Kaya`, `""` gets 422 `name_required`, and one `me.updated` audit row is written.
  - Web: the Profil card saves the name with `PATCH /api/me {name}`. The Dil select offers `Türkçe, English, Română, Deutsch, Français` and saves `{locale: "en"}`.
- [ ] **Step 2: Run** both. Expected: FAIL.
- [ ] **Step 3: Implement** the Profil card from demo `P.settings`:
  - the avatar, name and role;
  - Ad soyad;
  - E-posta, disabled, with the help text `Giriş kodu bu adrese gelir.`;
  - Kaydet.
  - The language select goes into the Görünüm card.
- [ ] **Step 4: Run** the Rust check, then `npm run typecheck && npm test`. Expected: PASS.
- [ ] **Step 5: Commit** `feat(surfaces): profile name and language setting` with `Refs #9`.

### Task 4: Today screen

**Files:** Create `web/src/pages/today/TodayPage.tsx` and `today.test.tsx`. Modify `web/src/App.tsx` (`today`, and `/`).

**Interfaces:** It ports demo `P.today` for all three roles:
- **Header:**
  - `Günaydın, <first name>` for admins and partners;
  - `Hoş geldiniz, <first name>` with the firm name for a client;
  - the subtitle is `dayName()` (for example `Çarşamba, 9 Aralık 2026`), computed from `todayIso()`.
- **Admin KPIs:**
  - `Müşterilerden alınacak`: the `remaining` totals of `/api/charges?status=open`.
  - `Vadesi geçen`: `?status=overdue`, with a bar showing the overdue count out of the open count.
  - `<Month> tahsilatı`: `/api/payments` in this month, refunds subtracted, per currency.
  - `Ortaklara ödenecek`: the positive partner `balance` from `/api/partners`, per currency. The sub-line `Alınacak: …` shows the negative balances.
- **Admin cards:**
  - `Vadesi geçen ödemeler`: the top 5 by date, with days overdue.
  - `Bugünün görevleri`: open tasks due on or before today.
  - `Cevap bekleyen talepler`: status new, review, info or approval.
  - `Yaklaşan hatırlatıcılar`: open reminders.
- **Partner:**
  - balance KPIs per currency from `/api/account`, plus `Müşterilerinizden alınacak` and `Vadesi geçen`;
  - cards: `Müşterilerinizin talepleri`, `Vadesi geçen ödemeler`, `Görevleriniz` and `Hatırlatıcılarınız`.
- **Client:**
  - KPIs `Açık bakiye`, `Vadesi geçen` and `Açık talepler`;
  - cards: `Ödenmemiş borçlar`, `Talepleriniz` (5) and `Son ödemeleriniz` (5).
- **Buttons, hidden in view-as:**
  - admin: `Talep` and `Ödeme gir`;
  - partner: `Talep`;
  - client: `Yeni talep`.
- Every card ends with the demo's `more()` link to its page.

- [ ] **Step 1: Failing tests:**
  - `admin_today_kpis_per_currency`: open EUR 1 000,00 and TRY 500,00 render as two lines.
  - `partner_today_shows_own_balance`.
  - `client_today_shows_open_balance_and_requests`.
  - `today_in_view_as_has_no_write_buttons`.
- [ ] **Step 2: Run** `.superpowers/tools/npm.sh "npx vitest run src/pages/today"`. Expected: FAIL.
- [ ] **Step 3: Implement**, reusing `Kpi`, `CurrencyLines`, `TaskRows`, `ReminderRows`, `RequestRows` (a port of `reqRows`) and the charge table.
- [ ] **Step 4: Run** `npm run typecheck && npm test && npm run build`. Expected: PASS.
- [ ] **Step 5: Commit** `feat(surfaces): Today screen for three roles` with `Refs #9`.

### Task 5: Search dialog (⌘K)

**Files:** Create `web/src/shell/SearchDialog.tsx`, tested in `web/src/shell/Shell.test.tsx`. Modify `Shell.tsx`.

- [ ] **Step 1: Failing tests:**
  - Clicking the search button, or ⌘K / Ctrl+K, opens the `Ara` dialog with the input `Unvan, talep numarası ya da görev`.
  - Typing debounces by 200 ms and calls `/api/search?q=…`.
  - Results render as the demo's `.sres` buttons.
  - Enter or a click opens the result: a client goes to `/clients/<id>`, a request to `/requests/<id>`, and a task to `/tasks`.
  - No results shows `Sonuç yok.`
- [ ] **Step 2: Run** and expect FAIL. **Step 3: Implement.** **Step 4: Run** the web suite and expect PASS. **Step 5: Commit** `feat(surfaces): global search dialog` with `Refs #9`.

### Task 6: Users page, invite and view-as

**Files:** Create `web/src/pages/users/{UsersPage,UserTable,InviteDialog}.tsx` and `users.test.tsx`. Modify `App.tsx` and `ClientPage.tsx` (the `kisi` tab, admin only).

- **Users page:**
  - Header `Kullanıcılar`, with the subtitle `Üç rol: yönetici her şeyi görür, ortak kendi hizmetlerini, müşteri kendi hesabını.`
  - The button `Davet et`.
  - Three cards: `Yöneticiler`, `Ortaklar` and `Müşteri kullanıcıları`, each with a `cnt2` count.
- **`UserTable`, a port of `userTable`:**
  - Columns Kişi, Rol, Müşteri and Durum. The badges are `Aktif` (ok), `Davet edildi` (wa) and `Kapalı`.
  - The admin actions:
    - `Gözünden gör`: starts `POST /api/view-as`, then opens `/`;
    - `Kapat` / `Aç`: `PATCH /api/users/{id} {status}`.
  - An admin cannot disable themself; the server already refuses this.
- **`InviteDialog`, a port of `A.invite`:**
  - Ad soyad, E-posta, and the Rol choice.
  - A Müşteri select, shown for the client role.
  - The note `Kişi bu adrese gelen kodla giriş yapar.`
  - The toast `Davet edildi`. No email is sent, so the demo's `Davet gönderildi` would be wrong.
- **Client tab `kisi`:** the card `Panele giriş yapabilenler`, holding that client's users and a `Davet et` link that opens the dialog preset to the client.

- [ ] **Step 1: Failing tests:**
  - Three cards with counts.
  - `Gözünden gör` posts `{user_id}` and navigates to `/`.
  - Inviting a client user sends `client_id`.
  - In view-as the action column is absent.
- [ ] **Step 2: FAIL. Step 3: Implement. Step 4: PASS. Step 5: Commit** `feat(surfaces): users page, invite and view-as` with `Refs #9`.

### Task 7: Audit page and client history tab

**Files:** Create `web/src/pages/audit/{AuditPage,AuditTable,labels}.tsx` and `audit.test.tsx`. Modify `App.tsx` and `ClientPage.tsx` (the `gecmis` tab, admin only).

- **`labels.ts`** maps every audit action in the codebase to a Turkish sentence stem, for example:
  - `request.created` → `Talep açıldı`;
  - `payment.created` → `Ödeme kaydedildi`;
  - `charge.generated` → `Borç oluşturuldu`;
  - `task.auto_done` → `Görev talep tamamlanınca kapandı`.
  - An unknown action shows the raw code.
- **`AuditTable`, a port of `auditTable`:**
  - Columns Zaman (date and `HH:MM`), Kim (avatar and name, or `Sistem`), and Ne oldu.
  - Ne oldu is the label, then ` · <subject>`, then ` · <client name>` when it differs from the subject.
  - In view-as rows, the actor reads `Ayşe (Can olarak)`.
  - `Daha fazla` loads the next page.
- **Page:** the header `Değişiklik geçmişi`, with the subtitle `Kim, ne zaman, neyi değiştirdi. Kayıtlar silinemez.`

- [ ] **Step 1: Failing tests:**
  - A row renders `Talep açıldı · #1004 · Alfa`.
  - A system row shows `Sistem`.
  - A test checks that the `labels` keys cover every action string found by `grep` in `src/`, kept as a fixture list in the test.
- [ ] **Step 2: FAIL. Step 3: Implement. Step 4: PASS. Step 5: Commit** `feat(surfaces): audit page and client history` with `Refs #9`.

### Task 8: Playwright across roles and themes

**Files:** Create `web/tests/e2e/surfaces.spec.ts`. Seed a fifth admin, `surf-admin`, in `server.mjs` and `paths.mjs`.

- [ ] **Step 1: Write the spec.**
  - The admin:
    1. Invites a partner and a client user through the UI.
    2. Opens Today, Users, Değişiklik geçmişi and Ayarlar.
    3. Searches for the new client with ⌘K and opens it.
    4. Starts `Gözünden gör` on the partner. The banner shows `… olarak görüntülüyorsunuz · salt okunur`.
    5. Leaves the preview.
  - The partner and the client each sign in and open Today.
  - Each page is checked with the existing `contrastBothThemes` (light and dark), on desktop and mobile.
- [ ] **Step 2: Run** the cargo build, the npm build, then `.superpowers/tools/e2e.sh`. Expected: every spec passes (12 on two projects).
- [ ] **Step 3: Commit** `test(surfaces): Playwright for Today, search, users, view-as and audit` with `Refs #9`.
