# Else Rewrite — Plan 4: Work Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Tasks, reminders and recurring tasks, end to end, as specified in spec §8 and drawn in the approved demo (`P.tasks`, `taskRows`, `remRows`, `newTask`, `newRem`, `newRec`, the client page's Görevler tab). This includes tasks linked to requests.

**Architecture:**
- **Recurrence rules** live in `src/domain/work.rs` as pure date functions, tested without a database.
- **Routes:** one module per resource: `tasks`, `reminders` and `recurring`. Every write runs in one transaction with `idempotency::run` and its audit row, and every read is filtered by a `*_where` SQL helper.
- **Request link:** `src/work.rs` holds the two database hooks that the request routes call:
  - assignment creates or moves the linked task;
  - the request reaching `done` completes it.
- **Jobs:**
  - The hourly job generates due recurring tasks.
  - A new one-minute job fires due reminders as notification rows and wakes the push worker.
  - The push worker learns the `reminder` notification kind.
- **Frontend:** the React pages port the demo's `P.tasks` with its three tabs, the three dialogs and the client page's Görevler tab.

**Tech Stack:** Same as Plan 3. No new crates or npm packages.

**Spec:** `docs/superpowers/specs/2026-12-08-else-rewrite-design.md` (§4, §8, §9, §11, §13). Design: `docs/design/demo.html`. Issue: #8.

## Global Constraints

- **Client role:** every route in this plan answers 404 for a client, including in view-as of a client (spec §4, §8 "Müşteri rolü bu bölümü hiç görmez").
- **Visibility (spec §4 "Görevler ve hatırlatıcılar")** is enforced in SQL `WHERE`; an item the actor cannot see returns 404.
  - Admins see everything.
  - A partner sees an item that is theirs (task or recurring assignee, reminder owner), or whose `client_id` is a client visible to them (`clients_where`).
- **Who may write:**
  - Create:
    - An admin may assign a task or a recurring task to any admin or partner whose status is `invited` or `active`.
    - A partner may assign only to themself.
    - A reminder's owner is always the caller.
  - The optional `client_id` must be a client the caller sees and that is not archived.
  - Completing or reopening a task: anyone who sees it.
  - Marking a reminder done, and pausing or resuming a recurring task: an admin, or the item's owner or assignee.
- **Errors:** 422 with these codes:
  - `title_required`: empty after trimming, or over 200 characters. A reminder's text follows the same limit.
  - `assignee_invalid`, `client_invalid`.
  - `date_invalid`: dates are `YYYY-MM-DD`.
  - `at_invalid`: `YYYY-MM-DDTHH:MM`, or a time that does not exist in the timezone.
  - `rule_invalid`.
- **Times:**
  - `due_date` and `next_date` are calendar dates in `config.timezone`.
  - The client sends a reminder `at` as local `YYYY-MM-DDTHH:MM`. The server stores it as UTC `%Y-%m-%dT%H:%M:%SZ`, converted with `config.timezone`; on an ambiguous time it takes the earliest.
  - "Today" is `clock::today(&config)`.
- **Recurrence (spec §8):**
  - `freq` is `daily`, `weekly` or `monthly`, with an interval of 1–365.
  - Weekly needs one `weekday` (1 = Monday … 7 = Sunday, ISO), as the §11 schema has one column. Monthly needs one `monthday` (1–31).
  - A month without that day uses its last day, and the next month goes back to the chosen day: no drift.
  - Generation is idempotent through the existing unique index `tasks_recurring_due(recurring_id, due_date)`. Missed runs after downtime are filled in, at most 366 per rule per job run.
- **Linked tasks (demo `setAssignee`, `approve`):**
  - Assigning a request creates its linked task when there is none:
    - title = request title;
    - client = request client;
    - assignee = the new assignee;
    - due = today + 2 days;
    - group = `"<client name> · talepler"`.
  - Otherwise assignment moves the open linked task to the new assignee.
  - The request reaching `done` completes every open linked task. A cancelled request leaves them alone.
- **Audit:** the actions are `task.created`, `task.done`, `task.reopened`, `reminder.created`, `reminder.done`, `recurring.created`, `recurring.paused` and `recurring.resumed`. The system actions `task.generated`, `task.linked`, `task.auto_done` and `reminder.fired` go through `audit::record_system`. Audit rows never carry the title or the text.
- **Notifications:**
  - A fired reminder inserts one notification `kind = 'reminder'`, `ref = <reminder id>` for its owner, unless the owner is disabled.
  - Its push payload is `{"k":"reminder","u":"/tasks?t=rem"}`: no text and no number.
  - No email, ever.
- **Existing rules carry over:**
  - Every write sends `request_id`.
  - View-as rejects every write.
  - The copy is Turkish and taken from the demo, through `web/src/i18n/tr.ts`.
  - Icons are Font Awesome free-solid; the demo's `fa-regular fa-bell` becomes the solid bell.
  - Tests use synthetic data only.

## Review Focus

1. **Day 29–31 rules across short months.** A monthly rule on the 31st runs 31 Jan → 28 Feb (29 in a leap year) → 31 Mar, not 28 Mar. An interval-12 rule on 29 Feb runs to 28 Feb 2027 and back to 29 Feb 2028. Test: `monthday_clamps_without_drift` (Task 1).
2. **The server was down for days.** Missed occurrences are created once each, with their own due dates. A second job run, or two runs racing, creates nothing more. Test: `generation_fills_missed_runs_once` (Task 5).
3. **A partner reaches a task they must not see** by id: a task assigned to an admin, for a client that is not theirs. Expected 404, for the read and for the done toggle. A client gets 404 on every route. Test: `visibility_by_role` (Task 2).
4. **A request is reassigned, then approved twice.** One linked task follows the assignee, and it is completed once. Auto-approval after a manual approval adds no second audit row. Test: `linked_task_follows_assignment_and_closes_once` (Task 3).
5. **A reminder set in the past, or due while the server was down.** It fires once on the next minute tick, and never again after a restart. A disabled owner gets no notification, but the reminder is still marked fired. Test: `reminder_fires_once` (Task 4).

---

## File Structure

**Backend**
- `migrations/0006_work.sql`: `reminders.fired_at`; indexes `tasks_request(request_id)`, `reminders_due(at) WHERE fired_at IS NULL AND done_at IS NULL` and `recurring_due(next_date) WHERE active = 1` (Task 1).
- `src/domain/work.rs`: `Freq`, `Rule`, `first_on_or_after` and `advance` (Task 1).
- `src/domain/visibility.rs`: `tasks_where`, `reminders_where` and `recurring_where` (Task 1).
- `src/routes/tasks.rs`, `src/work.rs` (Tasks 2–3).
- `src/routes/reminders.rs`, `src/jobs.rs` (minute loop), `src/push.rs` (reminder payload) (Task 4).
- `src/routes/recurring.rs`, `src/jobs.rs` (hourly generation) (Task 5).
- Tests: `tests/work_domain.rs`, `tests/tasks.rs`, `tests/reminders.rs`, `tests/recurring.rs`. `tests/support/mod.rs` gains `insert_task`.

**Frontend**
- `web/src/api/work.ts`: types and hooks (Task 6).
- `web/src/pages/tasks/{TasksPage,TaskRows,ReminderRows,RecurringTable,NewTaskDialog,NewReminderDialog,NewRecurringDialog,rule}.tsx|ts` (Task 6).
- `web/src/pages/clients/ClientPage.tsx` Görevler tab, `web/public/sw.js` reminder label (Task 6).
- `web/tests/e2e/work.spec.ts` (Task 7).

---

### Task 1: Schema, recurrence rules and visibility

**Files:**
- Create: `migrations/0006_work.sql`, `src/domain/work.rs`, `tests/work_domain.rs`
- Modify: `src/db/migrate.rs` (version 6), `src/domain/mod.rs`, `src/domain/visibility.rs`, `tests/db.rs` (versions `[1, 2, 3, 4, 5, 6]`)

**Interfaces:**
- Produces:
  - `pub enum Freq { Daily, Weekly, Monthly }`, serde `snake_case`, with `as_str()`/`parse`.
  - `pub struct Rule { pub freq: Freq, pub interval: u16, pub weekday: Option<u8>, pub monthday: Option<u8> }`
  - `impl Rule { pub fn validate(&self) -> Result<(), &'static str> }`. It returns `Err("rule_invalid")` when:
    - the interval is outside 1–365;
    - a weekly rule's `weekday` is missing or outside 1–7, or a monthly rule's `monthday` is missing or outside 1–31;
    - the rule carries the other field (a daily rule with either, a weekly rule with a monthday, a monthly rule with a weekday).
  - `pub fn first_on_or_after(rule: &Rule, from: NaiveDate) -> NaiveDate`. It returns the first date on or after `from` that matches the rule:
    - daily: `from` itself;
    - weekly: the next matching weekday;
    - monthly: the `monthday` in `from`'s month, clamped to the month's end, if that date is not before `from`; otherwise the same in the next month.
  - `pub fn advance(rule: &Rule, d: NaiveDate) -> NaiveDate`: `d + interval` days, `d + 7·interval` days, or `monthday` clamped in the month `interval` months after `d`'s month.
  - `visibility::tasks_where(scope)` (alias `t`), `reminders_where(scope)` (alias `m`) and `recurring_where(scope)` (alias `g`). Each binds `:scope` like the existing helpers:
    - All: `(:scope = '' OR 1)`.
    - Partner: the owner/assignee column `= :scope`, OR the alias's `client_id IS NOT NULL` and the partner-sees-client `EXISTS` of `requests_where`.
    - Client: `0 AND :scope = :scope`.

- [ ] **Step 1: Write the failing tests in `tests/work_domain.rs`**

```rust
fn d(s: &str) -> NaiveDate { s.parse().unwrap() }
fn rule(freq: Freq, interval: u16, weekday: Option<u8>, monthday: Option<u8>) -> Rule { Rule { freq, interval, weekday, monthday } }

#[test]
fn monthday_clamps_without_drift() {
    let r = rule(Freq::Monthly, 1, None, Some(31));
    assert_eq!(first_on_or_after(&r, d("2027-01-15")), d("2027-01-31"));
    assert_eq!(advance(&r, d("2027-01-31")), d("2027-02-28"));
    assert_eq!(advance(&r, d("2027-02-28")), d("2027-03-31"));
    assert_eq!(advance(&r, d("2028-01-31")), d("2028-02-29"));
    let leap = rule(Freq::Monthly, 12, None, Some(29));
    assert_eq!(first_on_or_after(&leap, d("2028-02-01")), d("2028-02-29"));
    assert_eq!(advance(&leap, d("2028-02-29")), d("2029-02-28"));
    assert_eq!(first_on_or_after(&rule(Freq::Monthly, 1, None, Some(10)), d("2026-12-11")), d("2027-01-10"));
}

#[test]
fn weekly_and_daily_intervals() {
    let mon = rule(Freq::Weekly, 2, Some(1), None);
    assert_eq!(first_on_or_after(&mon, d("2026-12-09")), d("2026-12-14")); // Wednesday → Monday
    assert_eq!(first_on_or_after(&mon, d("2026-12-14")), d("2026-12-14"));
    assert_eq!(advance(&mon, d("2026-12-14")), d("2026-12-28"));
    let sun = rule(Freq::Weekly, 1, Some(7), None);
    assert_eq!(first_on_or_after(&sun, d("2026-12-09")), d("2026-12-13"));
    let daily = rule(Freq::Daily, 3, None, None);
    assert_eq!(advance(&daily, d("2026-12-30")), d("2027-01-02"));
}

#[test]
fn invalid_rules() {
    for r in [rule(Freq::Daily, 0, None, None), rule(Freq::Daily, 366, None, None), rule(Freq::Weekly, 1, None, None),
              rule(Freq::Weekly, 1, Some(8), None), rule(Freq::Monthly, 1, None, Some(0)), rule(Freq::Monthly, 1, Some(1), Some(5)),
              rule(Freq::Daily, 1, Some(1), None)] {
        assert_eq!(r.validate(), Err("rule_invalid"), "{r:?}");
    }
    assert_eq!(rule(Freq::Monthly, 365, None, Some(31)).validate(), Ok(()));
}
```

- [ ] **Step 2: Run** `.superpowers/tools/cargo.sh "test --test work_domain"`. Expected: FAIL (module missing).
- [ ] **Step 3: Write `0006_work.sql`, `src/domain/work.rs` and the three visibility helpers.** The migration has `ALTER TABLE reminders ADD COLUMN fired_at TEXT;` and the three indexes from the File Structure.
- [ ] **Step 4: Run** the full Rust check (`fmt --check && clippy --all-targets -- -D warnings && test`). Expected: PASS; `tests/db.rs` sees 6 versions.
- [ ] **Step 5: Commit** `feat(work): schema, recurrence rules and visibility` with `Refs #8`.

---

### Task 2: Tasks API

**Files:**
- Create: `src/routes/tasks.rs`, `tests/tasks.rs`
- Modify: `src/routes/mod.rs`, `tests/support/mod.rs` (`pub async fn insert_task(state, assignee_id, client_id: Option<&str>, request_id: Option<&str>) -> String`)

**Interfaces:**
- Consumes: `tasks_where` (Task 1).
- Produces:
  - `GET /api/tasks?client_id=&state=open|all` (default `all`). It returns `{"items": [{id, title, client_id, client_name, assignee_id, assignee_name, due_date, group, done, request_id, request_number}]}`, ordered by `group`, then open before done, then `due_date` (nulls last), then `created_at`.
  - `POST /api/tasks {request_id, title, assignee_id, due_date?, client_id?, group?}` returns the item. An empty group becomes `"Genel"`, and the group is trimmed to at most 80 characters.
  - `POST /api/tasks/{id}/done {request_id, done: bool}` returns the item.
    - It sets `done_at` to now or NULL and audits `task.done` / `task.reopened`.
    - Sending the current state again changes nothing and writes no audit row.
  - `GET /api/tasks/assignees`: active and invited admins and partners as `[{id, name}]` for an admin; only the caller for a partner.

- [ ] **Step 1: Write the failing tests in `tests/tasks.rs`**
  - `create_list_and_toggle`:
    - An admin creates a task for a partner with a client and group `""`. It is listed with group `"Genel"` and `done: false`.
    - `done: true`, then `done: true` again, gives one `task.done` audit row.
    - `done: false` gives `task.reopened`.
  - `visibility_by_role`:
    - Partner p1 sees client A.
    - Tasks:
      - t1: assigned to p1, no client.
      - t2: assigned to an admin, client A.
      - t3: assigned to an admin, client B.
    - p1 lists `[t1, t2]`.
    - `POST /api/tasks/{t3}/done` returns 404 for p1, and t3 stays open.
    - A client gets 404 on `GET /api/tasks`, `POST /api/tasks` and `/done`.
    - An admin viewing as p1 lists `[t1, t2]`, and the admin's own write in view-as gets 403.
  - `partner_writes_are_limited`:
    - A partner assigning to another user gets 422 `assignee_invalid`.
    - A partner using client B gets 422 `client_invalid`.
    - An admin assigning to a client user or a disabled partner gets `assignee_invalid`.
    - Title `"  "` gets `title_required`, and `due_date: "2026-13-01"` gets `date_invalid`.
- [ ] **Step 2: Run** `.superpowers/tools/cargo.sh "test --test tasks"`. Expected: FAIL (404 route).
- [ ] **Step 3: Implement `src/routes/tasks.rs`.** Reject the client role at the top of each handler with `ApiError::NotFound`, using `scope(&actor).is_client()`.
- [ ] **Step 4: Run** the full Rust check. Expected: PASS.
- [ ] **Step 5: Commit** `feat(work): tasks API` with `Refs #8`.

---

### Task 3: Tasks linked to requests

**Files:**
- Create: `src/work.rs`
- Modify: `src/lib.rs`, `src/routes/requests.rs` (the `assign` action and `set_status`), `tests/tasks.rs`

**Interfaces:**
- Consumes: `set_status(tx, id, Status)` and the `assign` action in `src/routes/requests.rs`.
- Produces:
  - `pub fn link_request_task(tx: &Transaction, request_id: &str, assignee_id: &str, today: NaiveDate) -> Result<(), DbError>`. With no open linked task it creates one with the Global Constraints values and records `task.linked`. Otherwise it updates the open task's `assignee_id`.
  - `pub fn complete_request_tasks(tx: &Transaction, request_id: &str) -> Result<usize, DbError>` sets `done_at` on the open linked tasks and records one `task.auto_done` per task.
  - `set_status` calls `complete_request_tasks` when `status == Done`. That covers approval and auto-approval through one path.

- [ ] **Step 1: Write the failing test `linked_task_follows_assignment_and_closes_once` in `tests/tasks.rs`**
  - An admin assigns a dev request to admin a1. One task with `request_id` is created:
    - due is today + 2;
    - group is `"<client name> · talepler"`;
    - the title is the request title.
  - Reassigning to a2 leaves still one task, now with assignee a2.
  - Deliver, approve, then run `auto_approve(tx, now + 30 days)`. Result:
    - the task is done;
    - `SELECT COUNT(*) FROM audit WHERE action = 'task.auto_done'` = 1.
  - Cancelling a different assigned request leaves its task open.
- [ ] **Step 2: Run** `.superpowers/tools/cargo.sh "test --test tasks linked"`. Expected: FAIL (no task row).
- [ ] **Step 3: Implement `src/work.rs` and call it from `requests.rs`.**
- [ ] **Step 4: Run** the full Rust check. Expected: PASS, and the Plan 3 request tests are unchanged.
- [ ] **Step 5: Commit** `feat(work): tasks linked to requests` with `Refs #8`.

---

### Task 4: Reminders and their notifications

**Files:**
- Create: `src/routes/reminders.rs`, `tests/reminders.rs`
- Modify: `src/routes/mod.rs`, `src/jobs.rs`, `src/push.rs` (`DRAIN_SQL` and the payload), `tests/push.rs`

**Interfaces:**
- Consumes: `reminders_where` (Task 1), `notify`'s row shape (`notifications(id, user_id, kind, ref)`) and `push::drain`.
- Produces:
  - `GET /api/reminders?state=open|all` (default `open` = `done_at IS NULL`), ordered by `at`. Each item is `{id, text, at, owner_id, owner_name, client_id, client_name, fired, done}`.
  - `POST /api/reminders {request_id, text, at, client_id?}` returns the item.
  - `POST /api/reminders/{id}/done {request_id}` sets `done_at`, marks this reminder's notification read and audits `reminder.done`. Repeating it is a no-op.
  - `pub fn fire_due(tx: &Transaction, now: DateTime<Utc>) -> Result<usize, DbError>` in `src/routes/reminders.rs`:
    - It selects reminders with `fired_at IS NULL AND done_at IS NULL AND at <= now`.
    - It sets `fired_at`, inserts the notification (skipped for a disabled owner) and records `reminder.fired`.
  - `jobs::spawn` gains a 60-second loop. The loop runs `fire_due` and calls `push_wake.notify_one()` when the count is above 0.
  - `DRAIN_SQL` becomes a `LEFT JOIN requests`. A `reminder` row sends the Global Constraints payload; a request row sends the payload it sends today.
  - `GET /api/notifications` keeps listing request notifications only.

- [ ] **Step 1: Write the failing tests**
  - `tests/reminders.rs`:
    - `create_converts_local_time`: with timezone `Europe/Istanbul`, `at: "2026-12-15T10:00"` is stored and returned as `"2026-12-15T07:00:00Z"`. `"2026-12-15 10:00"` gets 422 `at_invalid`.
    - `reminder_fires_once`:
      - Setup:
        - r1 is in the past;
        - r2 is in the future;
        - r3 is past, but its owner is disabled.
      - `fire_due` returns 2 and inserts exactly one `kind = 'reminder'` notification, for r1. A second call returns 0.
      - `POST …/done` on r1 marks that notification read.
    - `reminder_visibility`: a partner lists their own reminders and those on their clients; another admin's reminder on client B is absent, and its `/done` is 404. A partner cannot mark done a visible reminder they do not own: 403.
  - `tests/push.rs`, `reminder_push_has_no_text`: with `FakePush`, `drain` sends `{"k":"reminder","u":"/tasks?t=rem"}` exactly.
- [ ] **Step 2: Run** `.superpowers/tools/cargo.sh "test --test reminders --test push"`. Expected: FAIL.
- [ ] **Step 3: Implement the routes, `fire_due`, the minute loop and the drain change.**
- [ ] **Step 4: Run** the full Rust check. Expected: PASS.
- [ ] **Step 5: Commit** `feat(work): reminders with in-app and push notification` with `Refs #8`.

---

### Task 5: Recurring tasks and generation

**Files:**
- Create: `src/routes/recurring.rs`, `tests/recurring.rs`
- Modify: `src/routes/mod.rs`, `src/jobs.rs`

**Interfaces:**
- Consumes: `Rule`, `first_on_or_after` and `advance` (Task 1); `recurring_where`.
- Produces:
  - `GET /api/recurring` returns `{"items": [{id, title, assignee_id, assignee_name, client_id, client_name, freq, interval, weekday, monthday, next_date, active}]}`, ordered by `active DESC, next_date`.
  - `POST /api/recurring {request_id, title, assignee_id, client_id?, freq, interval, weekday?, monthday?, start_date?}`:
    - `next_date = first_on_or_after(rule, start_date or today)`;
    - `start_date` before today gets `date_invalid`;
    - the assignee and client rules follow Task 2.
  - `POST /api/recurring/{id}/active {request_id, active: bool}`. Resuming sets `next_date = first_on_or_after(rule, today)`, so a paused rule does not back-fill.
  - `pub fn generate(tx: &Transaction, today: NaiveDate) -> Result<usize, DbError>`. For each active rule with `next_date <= today`, it loops:
    - It runs `INSERT OR IGNORE` with `due_date = next_date`, `group_name = "Tekrarlayan"`, `recurring_id` and the rule's title, assignee and client.
    - It sets `next_date = advance(...)`.
    - It stops after 366 iterations, or when `next_date > today`.
    - It records `task.generated` per inserted row and returns the number inserted.
  - The hourly job calls `generate` after charge generation.

- [ ] **Step 1: Write the failing tests in `tests/recurring.rs`**
  - `generation_fills_missed_runs_once`:
    - Setup: a daily rule with `next_date` = today − 3.
    - `generate(today)` returns 4 (due today−3 … today), and `next_date` becomes today + 1.
    - Calling it again returns 0.
    - Resetting `next_date` to today − 3 by SQL and calling it again returns 0, because of the unique index, and leaves no duplicate rows.
  - `create_validates_and_sets_next_date`:
    - On Wednesday 2026-12-09, weekly Monday gets `next_date` `2026-12-14`.
    - `freq: "weekly"` without a weekday gets 422 `rule_invalid`.
    - `interval: 366` gets `rule_invalid`.
  - `pause_and_resume_does_not_backfill`: pause, move `today` 10 days ahead, resume; `next_date` is the first match on or after the new today, and `generate` creates one task.
  - `recurring_visibility`: the role rules of `visibility_by_role` (Task 2), applied to `/api/recurring`.
- [ ] **Step 2: Run** `.superpowers/tools/cargo.sh "test --test recurring"`. Expected: FAIL.
- [ ] **Step 3: Implement `src/routes/recurring.rs` and the job call.** The handlers take today from `clock::today`; tests call `generate` directly with explicit dates.
- [ ] **Step 4: Run** the full Rust check. Expected: PASS.
- [ ] **Step 5: Commit** `feat(work): recurring tasks and idempotent generation` with `Refs #8`.

---

### Task 6: Tasks page, dialogs and client tab

**Files:**
- Create:
  - `web/src/api/work.ts`
  - `web/src/pages/tasks/TasksPage.tsx`, `TaskRows.tsx`, `ReminderRows.tsx`, `RecurringTable.tsx`
  - `web/src/pages/tasks/NewTaskDialog.tsx`, `NewReminderDialog.tsx`, `NewRecurringDialog.tsx`
  - `web/src/pages/tasks/rule.ts`, `web/src/pages/tasks/tasks.test.tsx`
- Modify: `web/src/App.tsx` (route `tasks`), `web/src/pages/clients/ClientPage.tsx` (`gorev` tab), `web/src/i18n/tr.ts` (`work.*` and the new `err.*` codes), `web/public/sw.js` (`reminder: "Hatırlatıcı"`; body without `#number` when `n` is absent), `web/src/sw.test.ts`

**Interfaces:**
- Consumes: the API shapes from Tasks 2, 4 and 5.
- Produces:
  - Hooks:
    - `useTasks(params)`, `useCreateTask()`, `useToggleTask()`, `useAssignees()`;
    - `useReminders()`, `useCreateReminder()`, `useReminderDone()`;
    - `useRecurring()`, `useCreateRecurring()`, `useRecurringActive()`.
    - Every write invalidates `["tasks"]`, `["reminders"]` and `["recurring"]`.
  - `ruleLabel(r: {freq, interval, weekday, monthday}): string` in `rule.ts`, using this exact copy:
    - daily: `Her gün`, or `Her {n} günde bir`.
    - weekly: `Her {gün}`, or `{n} haftada bir {gün}`. Weekday names for 1–7: `pazartesi, salı, çarşamba, perşembe, cuma, cumartesi, pazar`.
    - monthly: `Her ayın {d}{ek}`, or `{n} ayda bir, ayın {d}{ek}`. The suffixes `ek` for 1–31 are `’i ’si ’ü ’ü ’i ’sı ’si ’i ’u ’u ’i ’si ’ü ’ü ’i ’sı ’si ’i ’u ’si ’i ’si ’ü ’ü ’i ’sı ’si ’i ’u ’u ’i`.
  - Page layout follows demo `P.tasks`:
    - Header: `Görevler`. Subtitle for an admin: `Tüm görevler, proje gruplarına göre.`; for a partner: `Size atanan ve müşterilerinizle ilgili görevler.`
    - The button reads `Yeni görev` / `Hatırlatıcı` / `Tekrarlayan görev`, by tab.
    - `Seg` tabs: `Görevler`, `Hatırlatıcılar`, `Tekrarlayan`. The tab is kept in the `?t=` query (`tasks|rem|rec`), so the push link opens Hatırlatıcılar.
    - The tasks tab shows grouped cards, each titled `<group><span class="cnt2">N açık</span>`, in a `grid2c`.
  - `TaskRows`, a port of `taskRows`:
    - a checkbox (`aria-label="Tamamlandı"`) for the toggle;
    - the client and assignee line;
    - the `#number` link to the request;
    - the date text `Bugün`, `N gün gecikti` (class `neg`) or the formatted date.
  - `ReminderRows`, a port of `remRows`, with one deviation: a `Tamamlandı` checkbox for the owner or an admin (Ruling in Task 6).
  - `RecurringTable`, a port of the demo table (Görev, Tekrar, Kime, Müşteri, Sonraki). It adds a `Durdur`/`Sürdür` button for an admin or the assignee.
  - The dialogs port `newTask`, `newRem` and `newRec`:
    - The `newTask` group field offers the existing group names as suggestions.
    - `newRec` replaces the demo's three presets with Tekrar (`Her gün` / `Her hafta` / `Her ay`), `Aralık` (1–365), and a `Gün` select (weekday or 1–31) shown for weekly and monthly.
- Ruling to record in the ledger when executing:
  - The reminder checkbox and the pause button are not in the demo. Without them, reminders and rules could never leave the lists.
  - Cost if wrong: two small controls the owner may not want.

- [ ] **Step 1: Write the failing tests in `web/src/pages/tasks/tasks.test.tsx` and `web/src/sw.test.ts`**
  - `groups tasks and toggles one`: with two groups mocked, both card titles show their `açık` counts. Clicking a checkbox posts `{done: true}` to `/api/tasks/t1/done`.
  - `rule labels`:
    - `ruleLabel({freq:"weekly",interval:1,weekday:1})` = `Her pazartesi`;
    - monthly 1 = `Her ayın 1’i`;
    - monthly interval 3, day 26 = `3 ayda bir, ayın 26’sı`;
    - daily 2 = `Her 2 günde bir`.
  - `recurring dialog sends the rule`: choosing `Her ay` and `Gün 31` posts `{freq:"monthly", interval:1, monthday:31}` with no weekday.
  - `partner sees only themself as assignee`: in `NewTaskDialog` for a partner, the Kime select has one option.
  - `?t=rem opens reminders`: the page rendered at `/tasks?t=rem` shows the Hatırlatıcılar tab selected.
  - sw: `{k:"reminder", u:"/tasks?t=rem"}` shows the body `Hatırlatıcı` and keeps `/tasks?t=rem`.
- [ ] **Step 2: Run** `.superpowers/tools/npm.sh "npx vitest run src/pages/tasks src/sw.test.ts"`. Expected: FAIL.
- [ ] **Step 3: Implement the files above.** Format with `npx prettier --print-width 140`.
- [ ] **Step 4: Run** `.superpowers/tools/npm.sh "npm run typecheck && npm test && npm run build"`. Expected: PASS.
- [ ] **Step 5: Commit** `feat(work): tasks page, dialogs and client tab` with `Refs #8`.

---

### Task 7: Playwright

**Files:**
- Create: `web/tests/e2e/work.spec.ts`
- Modify: `web/tests/e2e/server.mjs` and `paths.mjs` only if a seeded partner is missing. Reuse `reqAdminEmail` / `reqPartnerEmail`.

- [ ] **Step 1: Write `work.spec.ts`**
  - The admin creates a task for the partner in group `E2E`, then logs out.
  - The partner opens Görevler, sees the task under `E2E` with `1 açık`, ticks it, and the card shows `0 açık`.
  - The partner adds a reminder, and it is listed under Hatırlatıcılar.
  - The admin adds a weekly Monday recurring task, and the table shows `Her pazartesi`.
  - Run on desktop and mobile, like the other specs.
- [ ] **Step 2: Run** `.superpowers/tools/cargo.sh build`, then `.superpowers/tools/npm.sh "npm run build"`, then `.superpowers/tools/e2e.sh`. Expected: all specs pass (10 on two projects).
- [ ] **Step 3: Commit** `test(work): Playwright flow for tasks, reminders and recurring tasks` with `Fixes #8`.
