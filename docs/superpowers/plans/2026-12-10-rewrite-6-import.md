# Else Rewrite — Plan 6: Legacy Import and Reconciliation Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** `else import --from <legacy.db> --data <dir>` copies the legacy SQLite into an empty Else database in one transaction, writes `import-report.md` and `import_log`, and exits non-zero on any unexplained difference. This plan closes issue #10.

**Architecture:**
- **Module:** a new `src/import/` module, one file per area:
  - `mod.rs`: `run`, the guards, the transaction and the `Ctx` struct;
  - `people.rs`, `money.rs`, `work.rs`, `requests.rs`: one mapper per §12.2 area;
  - `position.rs`: a verbatim port of legacy `allocation::position`;
  - `reconcile.rs`: the §12.3 checks;
  - `report.rs`: `Report`, the markdown writer and the `import_log` rows.
- **Connections:**
  - The source is a plain `rusqlite::Connection` opened `file:<path>?mode=ro&immutable=1`.
  - The target is the app's own `Db` at `<data>/else.db`, with migrations applied.
  - All writes happen in one `Db::write` closure, and the checks run inside it before commit.
  - If any check fails, the transaction still commits, but the command exits 1. Spec §12.1: the new system goes live only after a clean report, and a failed run is retried against a fresh, empty data directory.
  - An `Err` (a broken source or a violated invariant) rolls back. Any file already written is removed.
- **Ids:** legacy ids are kept as new ids, so every report line can be traced back to the legacy row. Requests are the exception: they get new numbers from 1000 upward, in `created_at` order.
- **Tests:** they use a synthetic legacy database.
  - It is built at test time from `tests/fixtures/legacy-schema.sql`, the final legacy DDL (schema only, no data), by `tests/support/legacy.rs`.
  - No database file is committed.

**Tech Stack:** Rust, rusqlite 0.40, chrono, chrono-tz, sha2. No new dependencies.

**Spec:** `docs/superpowers/specs/2026-12-08-else-rewrite-design.md` (§6 money, §11 data model, §12 import, §13 import test). Legacy reference: `../else-legacy` at tag `legacy-final` (`backend/migrations/sqlite/*`, `backend/src/operations/allocation.rs`, `commercial.rs` `PERIOD_SQL`). Issue: #10.

## Global Constraints

- **Source:** opened `mode=ro&immutable=1` and never written to. If a non-empty `<from>-wal` exists, refuse with `source_has_wal`, because `immutable` would silently ignore those rows.
- **Target:** refuse unless empty: zero rows in `users`, `clients`, `charges`, `requests`, `tasks` and `expenses`. Error: `target_not_empty`.
- **Money:** INTEGER minor units only, `i128` with checked arithmetic in `position.rs`. Never sum across currencies.
- **Customer data:**
  - Names and amounts go only to `<data>/import-report.md` and `import_log`.
  - Stdout and stderr print counts and the report path only.
  - Tests use synthetic data only.
- **Append-only triggers stay on.** Within each collection, payments and reversals are inserted in `collection_revision` order, so `payments_guard` and `refunds_guard` always see the legacy order.
- **Time formats:**
  - Instants become `%Y-%m-%dT%H:%M:%SZ`. The legacy format is microseconds with `Z`, so the fraction is dropped.
  - `request_items.created_at` keeps milliseconds (`%Y-%m-%dT%H:%M:%S%.3fZ`), so the thread order is stable.
  - Legacy instants that become dates (task `due_at`) convert in `APP_TIMEZONE` (default `Europe/Istanbul`).
- **Audit:** one `audit` row, `action='import'`, `entity='import'`, actor NULL, written in the same transaction.
- **Exit codes:**
  - `0`: clean report. Listed exceptions are allowed.
  - `1`: at least one check differs.
  - `2`: usage error, guard refusal or rollback.

## Mapping decisions the spec leaves open

These are fixed here, and each one shows up as a report line.

- **Partners:**
  - Legacy `commercial_partners` has no email column, so every partner gets `partner-<first 8 chars of id>@placeholder.invalid`.
  - Status is `invited`, or `disabled` if `archived_at` is set.
  - Each partner is listed under "Placeholder emails". Task 9 adds email editing for invited users, so the admin can enter the real address.
- **Admins:** legacy `users` become `role='admin'`, with the email lower-cased and trimmed. Status `active` keeps `activated_at = created_at`; `disabled` stays disabled.
- **Charge partner share:** `partner_share = collection.amount_minor − version.roise_share_minor`. This makes `amount − partner_share` equal the legacy `roise_share`. A negative result is an `Err`.
- **Charge due date:** NULL `due_date` falls back to `billing_date` for periods, and to `date(created_at)` otherwise. Such charges are listed under "Due date filled".
- **Charge period:**
  - Monthly charges keep `period_key` (`YYYY-MM`). One-time charges use `billing_date[..7]`.
  - Collections without a billing period become manual charges: no service and no period.
- **Cancellation:** `cancelled_at = coalesce(collection.cancelled_at, period.voided_at)`, set after the payments are inserted.
  - A cancelled charge with net paid > 0 cannot be represented, because `charges_cancel_guard` refuses it.
  - It is imported uncancelled, and its client's cancelled total is a failing check, listed under "Cancelled with payments".
- **`generated_through`:**
  - Monthly services: `max(latest period_key, period(next_date − 1 month))`, so the generator neither repeats nor backfills.
  - One-time services: `period(start_date)`.
- **Payment collectors:**
  - `collector='partner'`: the payment, plus `partner_moves(roisey_to_partner)` with the same amount, date and `paid_on`, for `coalesce(payment.partner_id, version.partner_id)`.
  - A reversal of such a payment adds `partner_moves(partner_to_roisey)` with the reversal amount and date. This is needed for a zero difference, because legacy `net_roise` excludes partner-collected reversals.
  - A partner-collected payment on a charge with no partner is listed as a failing check ("Partner collection without partner").
  - `collector IS NULL`: counted as paid to Roisey and listed under "Unknown collector".
- **Settlements:** the partner comes from the period's `version.partner_id`; NULL is an `Err`. The note is `reference` and `note` joined with ` · `, or NULL.
- **Expenses:**
  - Cancelled expenses are not imported; they are counted and listed.
  - `paid = (paid_minor = amount_minor)`. A partial payment is listed.
  - `category` is the category name. `note` is `vendor` and `description` joined with ` · `, or NULL.
- **Tasks:**
  - `cancelled` is skipped and counted. `done` becomes `done_at = completed_at`; every other status is open.
  - A NULL assignee becomes `created_by`, listed under "Assignee filled".
  - `group_name` is the title of the plan with an active link, through `milestone_task_links` and `milestones.plan_id`, with `unlinked_at IS NULL`. Otherwise `''`.
  - `request_id` is set from `technical_requests.task_id`.
- **Reminders:**
  - `pending` and `completed` are imported; `dismissed` is counted.
  - `text = title`, `at = instant(scheduled_at)`, `done_at = instant(completed_at)`.
  - `fired_at = <import time>` for every reminder whose `at` is in the past, so start-up sends no flood of pushes.
- **Recurring tasks:**
  - Only `active` and `paused`, from the current version (`number = current_version`).
  - Weekly: `weekday` is the ISO weekday of the version's `start_date`. Monthly: `monthday = anchor_day`.
  - `active = (status = 'active')`. `next_date` is kept.
- **Requests:**
  - **Fields:**
    - Status follows the §12.2 table.
    - Type: `bug`→bug, `design`/`content`/`performance`→change, `feature`/`integration`→new, `support`/`other`→question.
    - Priority: `high`/`critical`→urgent.
    - `opened_by = created_by`, `target='dev'`, `partner_id` NULL. `assignee_id` is kept.
  - **Thread:**
    - The first item is a `message` by `created_by`, holding `description` (and `reference_url` on a new line if set), at `created_at`.
    - Events follow in `sequence` order:
      - `created` is skipped;
      - `commented` becomes a `message` with `text`;
      - `delivered` with `delivery_id` becomes a `delivery` item: `summary`, plus `test_notes` and `implementation_url` on new lines if set, with the review decision as `delivery_result` (`approved`/`revision`);
      - other actions become `system` items: `accepted` → `{"e":"status","s":"review"}`; `started` and `reopened` → `{"e":"status","s":<mapped event status>}`; `rejected` → `{"e":"status","s":"cancelled"}`; `assigned` → `{"e":"assigned","u":<current assignee name>}`; `approved` → `{"e":"approved","u":<actor name>}`; `revision_requested` → `{"e":"revision"}`; `cancelled` → `{"e":"cancelled","u":<actor name>}`.
    - A non-comment event with non-empty `text`, and a review with a non-empty `reason`, also adds a `message` by its actor.
  - **Files:**
    - Evidence with `delivery_id` attaches to that delivery item. Evidence with only `request_id` attaches to the first message. Evidence with neither becomes a client file with `request_item_id` NULL.
    - Bytes go through `files::store`. The returned sha must equal `request_evidence.sha256`; a mismatch is an `Err`.

## Review Focus

1. **A backup taken while the old app was running has a `-wal` file next to it.** Expected: refuse with `source_has_wal` rather than silently import without the last writes. Test: `refuses_source_with_wal` (Task 2).
2. **Payments and reversals interleave on one collection:** pay 100, reverse 40, pay 40 on a 100 charge. Expected: the import succeeds, because the insertion order follows `collection_revision`, and net paid is 100. Test: synthetic fixture `C-interleave` checked in `synthetic_import_reconciles_to_zero` (Task 4).
3. **A refund of a partner-collected payment.** Expected: the partner balance still matches legacy `−remaining_to_roise`. Test: fixture `C-partner-refund` (Task 4) reconciled in Task 8.
4. **The import fails halfway**, for example on a bad file sha. Expected: no row in the target and no stray file under `<data>/files`. Test: `bad_evidence_sha_rolls_back_everything` (Task 7).
5. **The operator imports twice into the same data dir.** Expected: the second run refuses with `target_not_empty` and exit 2. The source is unchanged, with the same sha256 before and after. Test: `second_run_refuses_and_source_untouched` (Task 2).

---

### Task 1: Synthetic legacy database builder

**Files:**
- Create: `tests/fixtures/legacy-schema.sql`, the final legacy DDL. It is generated once by applying `../else-legacy/backend/migrations/sqlite/*.sql` in order, with stub deterministic SQL functions `audit_payload_valid` and `integration_account_valid`, then dumping `sqlite_master.sql` for every table, index and trigger. Commit the DDL only.
- Create: `tests/support/legacy.rs`
- Test: `tests/import.rs`

**Interfaces:**
- Produces: `pub fn build_legacy(path: &Path) -> LegacyIds` creates the synthetic legacy DB. `pub struct LegacyIds { pub admin: String, pub partner: String, pub client_a: String, pub client_b: String, … }` names the rows the tests assert on. `pub fn legacy_conn(path: &Path) -> rusqlite::Connection` opens it read-write and registers the two stub functions.
- **Fixture contents** (synthetic names such as "Vega Ltd" and "Orion SRL"):
  - two admins (one disabled) and two partners (one archived);
  - two clients, one with `legal_name` set and one archived;
  - two contacts;
  - **monthly agreements:**
    - `A-prop`: EUR, partner, proportional, versions 1 and 2, three periods;
    - `A-contract`: EUR, partner, contractual, one period with a partial payment;
    - `A-solo`: USD, no partner;
  - one one-time agreement;
  - **collections:**
    - one voided period;
    - one manual collection;
    - `C-interleave`: pay 10000, reverse 4000, pay 4000;
    - `C-partner-refund`: partner-collected 7000 on a 7000 charge, reversed 3500;
    - one NULL-collector payment on `A-prop`;
  - **settlements:** `partner_to_roise` and `roise_to_partner`;
  - **expenses:** paid, unpaid, partial and cancelled;
  - **tasks:**
    - done, open, cancelled, unassigned;
    - one linked through a milestone to a plan;
    - one linked to a request;
  - **reminders:** pending (past), pending (future), completed and dismissed;
  - **recurring tasks:** active weekly, paused monthly, cancelled;
  - **requests:**
    - one `approved` request with created, accepted, commented, delivered (and a `revision_requested` review with reason), delivered again (`approved` review) and approved events;
    - one `new` request;
    - one `rejected` request with text;
  - **evidence:**
    - a PNG on the first request;
    - a PDF on a delivery;
    - a client-level JPEG.

- [ ] **Step 1: Write the failing test** `legacy_fixture_builds_and_opens_read_only`: build into a tempdir, then open with `file:{path}?mode=ro&immutable=1`. Assert counts: `SELECT count(*) FROM collections` = the fixture count, `payments` ≥ 6, `request_evidence` = 3. Assert `PRAGMA quick_check` = `ok`.
- [ ] **Step 2: Run it to verify it fails.** Run `.superpowers/tools/cargo.sh "test --test import legacy_fixture"`. Expected: compile error, because `build_legacy` is missing.
- [ ] **Step 3: Generate `legacy-schema.sql`** as described above, then implement `build_legacy` with explicit `INSERT`s. Respect every legacy CHECK: revision chains, `collection_revision = expected_revision + 1`, `paid_minor` equal to net paid, `delivery_count`, and `task_id` for accepted requests.
- [ ] **Step 4: Run it to verify it passes.**
- [ ] **Step 5: Commit** `test(import): synthetic legacy database from the legacy schema`.

### Task 2: Command, guards and the transaction

**Files:**
- Create: `src/import/mod.rs`, `src/import/report.rs`
- Modify: `src/lib.rs` (`pub mod import;`), `src/main.rs` (`"import"` arm)
- Test: `tests/import.rs`

**Interfaces:**
- Produces:
  - `pub fn run(from: &Path, data_dir: &Path, tz: chrono_tz::Tz) -> Result<Summary, ImportError>`.
  - `pub struct Summary { pub report_path: PathBuf, pub differences: usize, pub counts: Vec<(&'static str, usize)> }`.
  - `pub enum ImportError { SourceHasWal, SourceOpen(String), TargetNotEmpty, Invariant(String), Db(DbError), Io(std::io::Error) }`, implementing `Display`.
  - `pub(crate) struct Ctx<'a> { pub src: &'a Connection, pub tx: &'a Transaction<'a>, pub data_dir: &'a Path, pub tz: Tz, pub now: String, pub report: Report, pub written: Vec<PathBuf> }`.
  - In `report.rs`, `Report`:
    - `note(section: &'static str, line: String)`;
    - `check(section: &'static str, item: String, legacy: String, imported: String)`, where `ok = legacy == imported`;
    - `explained(section: &'static str, item: String, amount: String, reason: &'static str)`;
    - `differences() -> usize`;
    - `write_log(tx) -> Result<(), DbError>` (one `import_log` row per check, note and explanation);
    - `markdown() -> String`.
  - `pub(crate) fn instant(s: &str) -> String` and `pub(crate) fn instant_ms(s: &str) -> String`.
- The mappers of Tasks 3–7 are `pub(crate) fn import_<area>(ctx: &mut Ctx) -> Result<(), ImportError>`. They are called in order: people, money, expenses, requests, work (tasks reference requests), then `reconcile::run(ctx)`.
- `main.rs`:
  - Usage: `else import --from <legacy.db> --data <dir>`. `tz` comes from `APP_TIMEZONE`, default `Europe/Istanbul`.
  - Prints `imported: <area> <n>` lines, then `report: <path>` and `differences: <n>`.
  - Exit codes follow the global constraints.

- [ ] **Step 1: Write the failing tests:**
  - `second_run_refuses_and_source_untouched`: run into an empty dir and succeed. Run again and get `TargetNotEmpty`. The source sha256 is equal before and after.
  - `refuses_source_with_wal`: write 1 byte to `<from>-wal` and get `SourceHasWal`.
  - `missing_source_is_an_error`: get `SourceOpen`.
  - `instant_drops_microseconds`: `instant("2026-03-04T05:06:07.123456Z") == "2026-03-04T05:06:07Z"` and `instant_ms(…) == "2026-03-04T05:06:07.123Z"`.
- [ ] **Step 2: Run them to verify they fail.**
- [ ] **Step 3: Implement** `run`, `Report`, `instant` and `instant_ms`, and the `main.rs` arm, with empty mappers for now. Write the `audit` row, then `report.write_log`. Write `import-report.md` after commit. On `Err`, remove every path in `ctx.written`.
- [ ] **Step 4: Run them to verify they pass.** Also run `cargo run -- import` with no args and expect exit 2 with the usage text.
- [ ] **Step 5: Commit** `feat(import): import command, guards and report skeleton`.

### Task 3: People and clients

**Files:**
- Create: `src/import/people.rs`
- Test: `tests/import.rs`

**Interfaces:**
- Consumes: `Ctx`, `Report` (Task 2).
- Produces: `import_people(ctx)`, which inserts users (admins and partners) and clients with their legacy ids. Notes go to "Placeholder emails" and "Client contacts": name, email and phone per contact.

- [ ] **Step 1: Write the failing test** `people_and_clients_map`:
  - the active admin is `role='admin'`, `status='active'`, email lower-cased;
  - the disabled admin is `disabled`;
  - the partner email is `partner-<id8>@placeholder.invalid` with status `invited`, and the archived partner is `disabled`;
  - the client with `legal_name` gets that name, and the archived client keeps `archived_at` (instant format);
  - the report markdown contains both partners under `## Placeholder emails` and both contacts under `## Client contacts`.
- [ ] **Step 2: Run it to verify it fails.**
- [ ] **Step 3: Implement `import_people`.**
- [ ] **Step 4: Run it to verify it passes.**
- [ ] **Step 5: Commit** `feat(import): admins, partners and clients`.

### Task 4: Services, charges, payments, refunds and partner moves

**Files:**
- Create: `src/import/money.rs`
- Test: `tests/import.rs`

**Interfaces:**
- Consumes: the user and client ids from Task 3.
- Produces: `import_money(ctx)`. Rows: `services`, `service_terms`, `charges`, `payments` (with `created_by = recorded_by`), `refunds` (with `reason`) and `partner_moves`, per the mapping decisions. Notes go to "Unknown collector", "Due date filled", "Cancelled with payments" and "Partner collection without partner".

- [ ] **Step 1: Write the failing test** `money_maps_with_legacy_order`:
  - `A-prop` has 2 `service_terms` with `partner_share = amount − roise_share`;
  - the service status is mapped, and `generated_through` follows the rule;
  - `C-interleave` has net paid 10000 in `charge_totals` and 3 payment and refund rows;
  - `C-partner-refund` produces one `roisey_to_partner` 7000 move and one `partner_to_roisey` 3500 move;
  - the voided period's charge has `cancelled_at` set;
  - the manual collection has `service_id` NULL;
  - the settlements become moves with mapped directions.
- [ ] **Step 2: Run it to verify it fails.**
- [ ] **Step 3: Implement `import_money`.**
  - Per collection, select `payments` and `payment_reversals` together:
    ```sql
    SELECT 'p', id, collection_revision … UNION ALL SELECT 'r', … ORDER BY collection_revision
    ```
  - Then set `cancelled_at` last.
  - Call `crate::domain::charges::period` for `YYYY-MM`.
- [ ] **Step 4: Run it to verify it passes.**
- [ ] **Step 5: Commit** `feat(import): services, charges, payments and partner moves`.

### Task 5: Expenses

**Files:**
- Modify: `src/import/money.rs` (`import_expenses`)
- Test: `tests/import.rs`

- [ ] **Step 1: Write the failing test** `expenses_map`:
  - paid has `paid=1`, unpaid has `paid=0`;
  - partial has `paid=0` and is listed under `## Expenses not fully paid`;
  - the cancelled expense is absent and listed under `## Cancelled expenses`;
  - `category` is the category name, and `note` joins vendor and description.
- [ ] **Step 2: Run it to verify it fails.**
- [ ] **Step 3: Implement `import_expenses(ctx)`.**
- [ ] **Step 4: Run it to verify it passes.**
- [ ] **Step 5: Commit** `feat(import): expenses`.

### Task 6: Tasks, reminders and recurring tasks

**Files:**
- Create: `src/import/work.rs`
- Test: `tests/import.rs`

**Interfaces:**
- Produces: `import_work(ctx)`. It runs after `import_requests`, so `tasks.request_id` can reference requests.

- [ ] **Step 1: Write the failing test** `work_maps`:
  - done has `done_at` set;
  - cancelled is absent and counted in `## Skipped`;
  - unassigned gets `assignee_id = created_by` and is listed;
  - the milestone-linked task has `group_name` equal to the plan title;
  - the request-linked task has `request_id` set;
  - `due_date` is the local date of `due_at` in `Europe/Istanbul` (fixture `due_at = 2026-03-01T22:30:00.000000Z` gives `2026-03-02`);
  - the past pending reminder has `fired_at` set, the future one has it NULL, completed has `done_at`, and dismissed is absent;
  - weekly recurring has `weekday` = the ISO weekday of `start_date`, paused monthly has `active=0` and `monthday = anchor_day`, and cancelled is absent.
- [ ] **Step 2: Run it to verify it fails.**
- [ ] **Step 3: Implement `import_work`.**
- [ ] **Step 4: Run it to verify it passes.**
- [ ] **Step 5: Commit** `feat(import): tasks, reminders and recurring tasks`.

### Task 7: Requests, thread items and files

**Files:**
- Create: `src/import/requests.rs`
- Test: `tests/import.rs`

**Interfaces:**
- Consumes: `crate::files::store(data_dir, bytes) -> io::Result<String>` and `crate::files::path_of`.
- Produces: `import_requests(ctx)`, which pushes every written file path to `ctx.written`.

- [ ] **Step 1: Write the failing tests:**
  - `requests_map`:
    - numbers are 1000, 1001 and 1002 in `created_at` order;
    - the `approved` request has `status='done'`, `rejected` has `cancelled`, and `type`/`priority` are mapped;
    - the approved request's items, in order: message (description), system `{"e":"status","s":"review"}`, message (comment), delivery (`delivery_result='revision'`), message (review reason), delivery (`approved`), system `{"e":"approved","u":…}`;
    - the PNG hangs on the first message and the PDF on its delivery;
    - the JPEG has `request_item_id` NULL;
    - each `files.sha256` equals the legacy value, and the file exists at `path_of`.
  - `bad_evidence_sha_rolls_back_everything`: the fixture variant with one evidence `sha256` column set to 64 zeros gives `Err(Invariant)`, `else.db` has 0 users, and `<data>/files` holds no file.
- [ ] **Step 2: Run them to verify they fail.**
- [ ] **Step 3: Implement `import_requests`.**
- [ ] **Step 4: Run them to verify they pass.**
- [ ] **Step 5: Commit** `feat(import): requests, thread and files`.

### Task 8: Reconciliation

**Files:**
- Create: `src/import/position.rs`, `src/import/reconcile.rs`
- Test: `src/import/position.rs` (unit tests), `tests/import.rs`

**Interfaces:**
- Produces:
  - `pub(crate) fn position(f: Funds) -> Result<i128, ImportError>`. It returns `remaining_to_roise`, with the same `Funds` fields and the same arithmetic as legacy `allocation.rs`.
  - `reconcile::run(ctx)`, whose checks use the sections below.
- **Checks (spec §12.3):**
  - `Clients`, per client and currency: charged (non-cancelled amount), cancelled, paid, refunded, remaining, and the charge, payment and refund counts.
    - Legacy side: `collections` joined with `billing_periods`.
    - New side: `charges` joined with `charge_totals`.
  - `Charges`, per charge: legacy `paid_minor` equals the new `net_paid`.
  - `Partners`, per partner and currency:
    - The new side is `domain::partner::balances(&ledger(tx, id)?)`.
    - The legacy side is `Σ −position(period)` over periods whose version has that partner. Voided periods count 0.
    - The explained part is `Σ (−position(adjusted) − (−position(legacy)))`. `adjusted` is the same period with `contractual=false`, and with NULL-collector net paid added to `roise_collected`.
    - Check `legacy + explained` against `new`.
    - Each non-zero explanation goes to `report.explained("Partner exceptions", …, reason)`, where the reason is `contractual` or `unknown collector`.
  - `Expenses`, per currency: total amount and total paid, both over non-cancelled expenses.
    - Legacy paid is `Σ paid_minor`; new paid is `Σ amount WHERE paid=1`.
    - A partial expense makes these differ. Its difference is `explained` under "Expense exceptions" (reason `partial payment`), and the check compares legacy against `new + explained`.
  - `Requests`: request count, item count (`events − created + deliveries + 1 per request + reasons`), file count, and one check per file sha256.

- [ ] **Step 1: Write the failing tests:**
  - Port the five legacy unit tests from `allocation.rs` into `position.rs`, asserting `remaining_to_roise` values verbatim.
  - `synthetic_import_reconciles_to_zero`:
    - `run` returns `differences == 0`;
    - the report contains `## Partner exceptions` with one `contractual` line and one `unknown collector` line;
    - `import_log` has `ok=0` count 0, and the `Charges` section has one row per collection.
  - `tampered_paid_minor_is_a_difference`: a fixture variant where one collection's `paid_minor` is off by 1 (legacy CHECKs allow it) gives `differences ≥ 1`, and the CLI exits 1.
- [ ] **Step 2: Run them to verify they fail.**
- [ ] **Step 3: Implement** `position` and `reconcile::run`. Use `i128` for every sum, and convert to string for the report.
- [ ] **Step 4: Run them to verify they pass.**
- [ ] **Step 5: Commit** `feat(import): zero-difference reconciliation`.

### Task 9: Real emails for placeholder partners

**Files:**
- Modify: `src/routes/users.rs` (`UpdateBody.email: Option<String>`)
- Modify: `web/src/pages/users/UserTable.tsx`, plus an edit control matching the existing rename control, and `web/src/i18n/*.ts`
- Test: `tests/users.rs`, `web/src/pages/users/users.test.tsx`

**Interfaces:**
- `PATCH /api/users/{id}` accepts `email`:
  - only while the target's `status = 'invited'`, otherwise 422 `email_locked`;
  - the email is normalized; invalid gives 422 `email_invalid`, and taken gives 409 `email_taken`;
  - one audit row `user.email`.
- New error key `err.email_locked` in all five locales, which `tests/i18n_codes.rs` enforces.

- [ ] **Step 1: Write the failing tests:**
  - `admin_sets_email_of_invited_user`: 200; a later `/api/auth/code` for that address sends a code.
  - `email_locked_after_activation`: 422.
  - A web test: the invited row shows an email edit button, and saving sends `email`.
- [ ] **Step 2: Run them to verify they fail.**
- [ ] **Step 3: Implement.**
- [ ] **Step 4: Run them to verify they pass.**
- [ ] **Step 5: Commit** `feat(users): set the real email of an invited user`.

### Task 10: Operator runbook and full rehearsal

**Files:**
- Create: `docs/import.md`
- Test: `tests/import.rs`

**`docs/import.md` covers:**
- how to copy the backup without a `-wal`, using `sqlite3 old.db ".backup clean.db"`;
- the command inside the container;
- reading the report;
- what each exception section means and the decision it needs;
- that a failed run is retried with a fresh `--data` dir;
- that the legacy file is archived untouched.

- [ ] **Step 1: Write the failing test** `cli_end_to_end`:
  - run the built binary (`env!("CARGO_BIN_EXE_else")`) with `import --from <fixture> --data <tmp>` and get exit 0;
  - stdout contains `differences: 0` and no fixture client name;
  - `<tmp>/import-report.md` exists;
  - then `serve`-free checks through `Db::open`: `charges::generate(tx, today)` creates no charge for a past period.
- [ ] **Step 2: Run it to verify it fails.**
- [ ] **Step 3: Write `docs/import.md`.** Fix whatever the test exposes.
- [ ] **Step 4: Run the full gates:**
  - `cargo fmt --check && cargo clippy --all-targets -- -D warnings && cargo test`;
  - `npm run typecheck && npm test`;
  - the e2e run.
- [ ] **Step 5: Commit** `docs(import): operator runbook and end-to-end rehearsal`.

## Execution notes (deviations found while building)

- **Placeholder emails** use the full legacy id (`partner-<id>@placeholder.invalid`). An 8-character prefix collided in the fixture, and could collide in real data.
- **Unknown collector:**
  - The legacy trigger `commercial_payment_collector` refuses a NULL collector on period collections. Such rows exist only from before that column existed.
  - On manual collections, NULL is the normal value. "Unknown collector" is therefore noted only when the charge has a partner.
  - The same trigger makes a partner collection without a period partner impossible. The check stays as a guard.
- **The legacy ledger triggers** (`payments_apply`, `reversals_apply`, `collections_ledger`) keep `paid_minor` equal to net paid. The fixture inserts through them, with `exact_sum` implemented in the test support.
- **The `C-partner-refund` case** is collection `K_P3`: partner-collected 80000, reversed 40000, settled 15000 back. Every amount in the fixture is in `tests/support/legacy.rs`.
- **Task order:** Task 7 (requests) was built before Task 6 (work), because tasks reference requests.
- **The email edit dialog** mounts only while editing. `Dialog` always renders its children, so a mounted-but-closed dialog would duplicate the field label on the page.
- **Fixes from the final review:**
  - A one-time service with no legacy period keeps `generated_through` NULL, so the generator still bills it.
  - The new section "Catch-up billing on first start" lists every active monthly service that the generator will backfill.
  - Changing the email voids pending login codes, and is audited as its own `user.email` row.
  - A hot `-journal` file is refused, like `-wal`.
  - The source path is escaped for the SQLite URI.
  - Invariant errors carry no amounts.
  - `instant_ms` pads short fractions.
