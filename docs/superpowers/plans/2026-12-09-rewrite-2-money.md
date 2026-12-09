# Else Rewrite — Plan 2: Money Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Clients, services with price history, automatic and manual charges, payments and refunds, the partner ledger and expenses, end to end (SQL, API, UI), as specified in spec §6 and drawn in the approved demo.

**Architecture:**
- Money rules live in pure Rust (`src/domain/`) and are unit-tested without a database.
- Each resource has one route module (`src/routes/`). The module checks the role, builds a visibility-scoped SQL query and writes the audit row and idempotency row in the same transaction.
- Charge generation is a domain function called at startup, every hour by a background task, and before a service is paused or ended.
- The React pages port the demo's `P.clients`, `P.client`, `P.services`, `P.charges`, `P.partners`, `P.partner`, `P.account` and `P.expenses` screens and their dialogs.

**Tech Stack:** Same as Plan 1 (Rust 1.99, axum 0.8, rusqlite 0.40, React 19, TanStack Query 5, Playwright). No new crates. No new npm packages.

**Spec:** `docs/superpowers/specs/2026-12-08-else-rewrite-design.md` (§4, §6, §11, §13). Design: `docs/design/demo.html`. Issue: #6.

## Global Constraints

- Amounts are `INTEGER` minor units in Rust (`i64`), SQL and JSON. No `f32`/`f64` anywhere in a money path. The frontend parses user input to minor units with integer string math; it never uses `Number` division on money.
- Selectable currencies: EUR, USD, TRY, GBP. JPY and KWD are read and shown only. Exponents come from the `currencies` table.
- Currencies are never summed together and never converted. Every total is a list of `{currency, amount}`.
- `payments`, `refunds`, `partner_moves` and `service_terms` are append-only. Corrections are new rows: a refund, a reverse partner move or a charge cancel.
- Every write body carries `request_id` (UUID). A repeated `request_id` returns the first response (`idempotency::run`).
- Every successful write records an audit row in the same transaction. The action names are fixed in each task.
- Visibility is enforced in SQL `WHERE` clauses (spec §4 table). A row that the actor cannot see returns 404, never 403.
- All money writes are admin-only. View-as rejects every write (the existing `Writer` extractor).
- "Today" is the calendar date in `Config::timezone` (`APP_TIMEZONE`).
- Partner earnings: `roisey = (net_paid × (amount − partner_share) + amount / 2) / amount` in `i128`, overflow-checked; `earning = net_paid − roisey` (legacy `allocation::position`, half-up).
- The UI copy is Turkish and taken from the demo. All UI strings go through `web/src/i18n/tr.ts`.
- Fonts: Jost and Cormorant Garamond. Icons: Font Awesome free-solid only.
- Tests use synthetic data only.

## Review Focus

1. **A monthly service paused across the 1st, then resumed.** No charge is created for the paused month, and none is created later as a "missed month". Test: `paused_month_is_not_backfilled_after_resume` (Task 3).
2. **A refund after the partner was already paid out.** The partner's earning goes down, and the balance turns negative ("partner owes Roisey"). It never errors. Test: `refund_after_payout_turns_balance_negative` (Task 6).
3. **Amount input with a thousands separator or in a currency with exponent 0 or 3** (`1.234,56` EUR, `1.234` JPY, `1,234` KWD). The parsed result is exact minor units. Test: `parseMinor` cases (Task 8).
4. **Two admins pay the same charge at the same moment.** The second payment that would exceed the remainder gets 409 `exceeds_remaining` (trigger), not a 500. Test: `overpay_is_409_not_500` (Task 5).
5. **A partner or client opens another client's charge, service or partner page by its id.** They get 404 and the response leaks nothing. Tests: `*_hidden_from_other_roles` in Tasks 2, 4, 5, 6.

---

## File Structure

**Backend**
- `migrations/0003_money.sql`: adds `services.generated_through`, the `charge_totals` view and the `expenses.note` column (Task 3).
- `src/domain/money.rs`: `roisey_portion`, `partner_earning`, `ChargeStatus` and per-currency totals (Task 1).
- `src/domain/clock.rs`: `today(&Config) -> NaiveDate` (Task 1).
- `src/domain/visibility.rs`: SQL scope fragments per role (Task 2).
- `src/domain/charges.rs`: `generate(tx, today)` and `generate_service(tx, service_id, today)` (Task 3).
- `src/domain/partner.rs`: `ledger(tx, partner_id)` and `balances(&[LedgerLine])` (Task 6).
- `src/jobs.rs`: the hourly charge job (Task 3).
- `src/routes/clients.rs` (Task 2), `src/routes/services.rs` (Task 4), `src/routes/charges.rs` (Task 5), `src/routes/partners.rs` (Task 6), `src/routes/expenses.rs` (Task 7), `src/routes/currencies.rs` (Task 2).
- Tests: `tests/money.rs`, `tests/clients.rs`, `tests/charges_gen.rs`, `tests/services.rs`, `tests/charges.rs`, `tests/partners.rs`, `tests/expenses.rs`. `tests/support/mod.rs` gains `insert_service`, `insert_charge` and `today()`.

**Frontend**
- `web/src/money.ts` and its test: `parseMinor`, `formatMinor`, `CurrencyTotals` (Task 8).
- `web/src/api/money.ts`: types and TanStack Query hooks for every endpoint in this plan (Task 8).
- `web/src/ui/{Kpi,Badge,Seg,Table,Empty,CurrencyLines}.tsx`: demo primitives (Task 8).
- `web/src/pages/clients/{ClientsPage,ClientPage}.tsx` (Task 9).
- `web/src/pages/services/{ServicesPage,ServiceDialog,NewServiceDialog}.tsx` (Task 9).
- `web/src/pages/charges/{ChargesPage,ChargeDialog,PayDialog,RefundDialog,NewChargeDialog}.tsx` (Task 10).
- `web/src/pages/partners/{PartnersPage,PartnerPage,AccountPage,PartnerView,MoveDialog}.tsx` (Task 11).
- `web/src/pages/expenses/{ExpensesPage,NewExpenseDialog}.tsx` (Task 11).
- `web/tests/e2e/money.spec.ts` (Task 12).

---

### Task 1: Money domain and clock

**Files:**
- Create: `src/domain/money.rs`, `src/domain/clock.rs`, `tests/money.rs`
- Modify: `src/domain/mod.rs`

**Interfaces:**
- Produces:
  - `pub fn roisey_portion(net_paid: i64, amount: i64, partner_share: i64) -> Result<i64, MoneyError>`
  - `pub fn partner_earning(net_paid: i64, amount: i64, partner_share: i64) -> Result<i64, MoneyError>` (`net_paid − roisey_portion`)
  - `pub enum MoneyError { Invalid, Overflow }`
  - `#[derive(Serialize)] #[serde(rename_all = "snake_case")] pub enum ChargeStatus { Cancelled, Paid, Overdue, Partial, Pending }`
  - `pub fn charge_status(cancelled: bool, amount: i64, net_paid: i64, due: NaiveDate, today: NaiveDate) -> ChargeStatus`
  - `#[derive(Serialize)] pub struct Total { pub currency: String, pub amount: i64 }`
  - `pub fn totals<I: IntoIterator<Item = (String, i64)>>(items: I) -> Vec<Total>`: sums per currency, drops zeros, sorts by currency code.
  - `pub fn today(config: &Config) -> NaiveDate` in `clock.rs`

- [ ] **Step 1: Write the failing tests in `tests/money.rs`**

```rust
#[test]
fn roisey_portion_matches_legacy_half_up() {
    // Legacy consulting fixture: total 70000, roise_share 20000 (partner_share 50000).
    assert_eq!(roisey_portion(1, 70000, 50000).unwrap(), 0);
    assert_eq!(roisey_portion(2, 70000, 50000).unwrap(), 1);
    for paid in [0, 1, 2, 3, 34999, 35000, 69999, 70000] {
        let r = roisey_portion(paid, 70000, 50000).unwrap();
        let e = partner_earning(paid, 70000, 50000).unwrap();
        assert_eq!(r + e, paid);
        assert!(r <= 20000 && e <= 50000);
    }
}

#[test]
fn wide_intermediates_do_not_overflow() {
    assert_eq!(roisey_portion(i64::MAX, i64::MAX, 0).unwrap(), i64::MAX);
    assert_eq!(partner_earning(i64::MAX, i64::MAX, i64::MAX).unwrap(), i64::MAX);
}

#[test]
fn invalid_inputs_are_rejected() {
    assert!(roisey_portion(1, 0, 0).is_err());
    assert!(roisey_portion(-1, 100, 10).is_err());
    assert!(roisey_portion(101, 100, 10).is_err());
    assert!(roisey_portion(50, 100, 101).is_err());
}

#[test]
fn cumulative_refund_reduces_earning() {
    // 1000 charge, partner 300. Paid 1000, refunded 400: net 600.
    assert_eq!(partner_earning(1000, 1000, 300).unwrap(), 300);
    assert_eq!(partner_earning(600, 1000, 300).unwrap(), 180);
}

#[test]
fn status_order_follows_spec() {
    let d = |s| NaiveDate::parse_from_str(s, "%Y-%m-%d").unwrap();
    let today = d("2026-12-09");
    assert_eq!(charge_status(true, 100, 100, d("2026-12-01"), today), ChargeStatus::Cancelled);
    assert_eq!(charge_status(false, 100, 100, d("2026-11-01"), today), ChargeStatus::Paid);
    assert_eq!(charge_status(false, 100, 40, d("2026-12-08"), today), ChargeStatus::Overdue);
    assert_eq!(charge_status(false, 100, 40, d("2026-12-09"), today), ChargeStatus::Partial);
    assert_eq!(charge_status(false, 100, 0, d("2026-12-09"), today), ChargeStatus::Pending);
}

#[test]
fn totals_never_mix_currencies() {
    let t = totals([("EUR".into(), 100), ("TRY".into(), 5), ("EUR".into(), 50), ("USD".into(), 0)]);
    assert_eq!(serde_json::to_value(&t).unwrap(), serde_json::json!([
        {"currency": "EUR", "amount": 150}, {"currency": "TRY", "amount": 5}
    ]));
}
```

Status order is the demo's `cstate`: cancelled, then paid, then overdue (due < today), then partial, then pending.

- [ ] **Step 2: Run `cargo test --test money` and verify it fails to compile (missing module).**

- [ ] **Step 3: Implement `money.rs` and `clock.rs`.** Validation: `amount > 0`, `0 ≤ partner_share ≤ amount`, `0 ≤ net_paid ≤ amount`, else `MoneyError::Invalid`. Use `i128` with `checked_mul`/`checked_add`. `today()` is `Utc::now().with_timezone(&config.timezone).date_naive()`. Map `MoneyError` to `ApiError::Internal` in `error.rs`.

- [ ] **Step 4: Run `cargo test --test money`. Expected: 6 passed.**

- [ ] **Step 5: Commit** `feat(money): partner earning rounding, charge status and per-currency totals`.

---

### Task 2: Clients API, currencies and visibility scopes

**Files:**
- Create: `src/routes/clients.rs`, `src/routes/currencies.rs`, `tests/clients.rs`
- Modify: `src/domain/visibility.rs`, `src/routes/mod.rs`, `src/app.rs` (merge routes), `tests/support/mod.rs`

**Interfaces:**
- Consumes: `Actor::effective()`, `Writer`, `idempotency::run`, `audit::record`, `require_admin`.
- Produces:
  - `pub enum Scope { All, Partner(String), Client(String) }`, built with `pub fn scope(actor: &Actor) -> Scope` from the effective identity.
  - `pub fn clients_where(scope: &Scope) -> (&'static str, Vec<String>)`: a SQL condition on alias `c` and its parameters.
    - Admin: `1`.
    - Partner: `EXISTS (SELECT 1 FROM services s JOIN service_terms t ON t.service_id = s.id WHERE s.client_id = c.id AND t.partner_id = ?)`.
    - Client: `c.id = ?`.
  - `services_where` (alias `s`) and `charges_where` (alias `ch`) follow the same pattern:
    - Partner, services: a service is visible when any of its terms has `partner_id = me`.
    - Partner, charges: `ch.partner_id = me`.
    - Client: `client_id = own client`.
  - Endpoints:
    - `GET /api/currencies` → `[{code, exponent, selectable}]`. `selectable` is true for EUR, USD, TRY and GBP.
    - `GET /api/clients` → `[{id, name, archived, open: [Total], overdue: [Total], open_requests: 0}]`.
      - Partner: `open` and `overdue` count only the partner's own charges.
      - Client: `open` and `overdue` cover all of their own charges.
      - `open_requests` is 0 until Plan 3.
    - `GET /api/clients/{id}` → the same fields as one row in `GET /api/clients`.
    - `POST /api/clients` `{request_id, name}` → client. Audit `client.created`.
    - `PATCH /api/clients/{id}` `{request_id, name?, archived?}` → client. Audit `client.updated` or `client.archived`.
  - `tests/support`: `insert_service(state, client_id, frequency, start, terms: &[(&str /*from*/, i64, &str /*cur*/, Option<&str> /*partner*/, i64)]) -> String` and `insert_charge(state, client_id, amount, currency, due, partner: Option<(&str, i64)>) -> String`.

- [ ] **Step 1: Write the failing tests in `tests/clients.rs`.**
  - `admin_creates_renames_and_archives_client`: POST returns 200 `{id, name}`. PATCH name and `archived: true` work. The audit actions in order are `client.created`, `client.updated`, `client.archived`. A repeated POST `request_id` returns the same `id`.
  - `blank_name_is_422`: `{"name": "  "}` returns 422 `name_required`.
  - `partner_sees_only_shared_clients_by_name`: clients A and B; partner P shares a service with A only. `GET /api/clients` as P returns `[A]`. `GET /api/clients/{B}` returns 404.
  - `client_sees_only_own_firm`: the client user of A gets `[A]` from the list and 404 for B.
  - `open_totals_are_per_currency`: A has an EUR charge of 10000 (4000 paid) and a TRY charge of 500. The admin list shows `open == [{EUR, 6000}, {TRY, 500}]`.
  - `non_admin_writes_are_403`: a partner's POST returns 403.
  - `currencies_list_marks_selectable`: JPY has `selectable == false` and `exponent == 0`.
- [ ] **Step 2: Run `cargo test --test clients`. Expected: FAIL (404 on `/api/clients`).**
- [ ] **Step 3: Implement the scope helpers and the two route modules.** Open totals come from the `charge_totals` view (see Task 3). This task needs the view, so Task 3's migration is created here first: write `migrations/0003_money.sql` now with the view, and Task 3 adds the column.
- [ ] **Step 4: Run `cargo test --test clients`. Expected: 7 passed. Run the full `cargo test`.**
- [ ] **Step 5: Commit** `feat(clients): client API with SQL visibility scopes and per-currency open totals`.

`migrations/0003_money.sql` (complete; Task 3 relies on it):

```sql
ALTER TABLE services ADD COLUMN generated_through TEXT;   -- 'YYYY-MM' of the last period handled
ALTER TABLE expenses ADD COLUMN note TEXT;
CREATE VIEW charge_totals AS
SELECT ch.id AS charge_id,
       COALESCE((SELECT SUM(p.amount) FROM payments p WHERE p.charge_id = ch.id), 0)
     - COALESCE((SELECT SUM(r.amount) FROM refunds r JOIN payments p ON p.id = r.payment_id
                 WHERE p.charge_id = ch.id), 0) AS net_paid
FROM charges ch;
```

Remaining amount is `CASE WHEN cancelled_at IS NULL THEN amount - net_paid ELSE 0 END`. Status filters in SQL use the same order as `charge_status`.

---

### Task 3: Charge generation

**Files:**
- Create: `src/domain/charges.rs`, `src/jobs.rs`, `tests/charges_gen.rs`
- Modify: `src/main.rs` (spawn the job after the DB opens), `src/lib.rs`

**Interfaces:**
- Consumes: `today()`, `migrations/0003_money.sql`.
- Produces:
  - `pub fn generate(tx: &Transaction, today: NaiveDate) -> Result<usize, DbError>`: the number of charges inserted.
  - `pub fn generate_service(tx: &Transaction, service_id: &str, today: NaiveDate) -> Result<usize, DbError>`
  - `pub fn spawn(state: AppState)` in `jobs.rs`: runs `generate` once at startup, then every 3600 s, in a write transaction. A failure logs at `error` and retries next tick.

Rules (spec §6.3 plus rulings in this plan):
- **Monthly services:**
  - Periods are `YYYY-MM`. A service's `start_date` must be the 1st of a month (Task 4 enforces this).
  - Each period from `max(start month, generated_through + 1)` to the current month gets one charge. Only periods whose 1st is ≤ `end_date` (when set) qualify. The service must be `active`.
  - The charge's `due_date` is the period's 1st, and its `description` is the service name.
  - The charge copies `amount`, `currency`, `partner_id` and `partner_share` from the term with the greatest `effective_from` ≤ the period's 1st.
  - `INSERT OR IGNORE` on `(service_id, period)`, then set `generated_through` to the current month.
- **Once services:** one charge with `period = NULL` and `due_date = start_date`, created when `start_date ≤ today`. `generated_through` is then set so the charge is never repeated.
- **Paused and ended services:** generate nothing. On resume, Task 4 sets `generated_through` to the current month, so paused months are never backfilled.
- **Audit:** each generated charge writes an audit row `charge.generated` with `actor_id NULL`.

- [ ] **Step 1: Write the failing tests in `tests/charges_gen.rs`.**
  - `monthly_service_creates_one_charge_per_month_up_to_today`: start `2026-09-01`, today `2026-12-09`. 4 charges with periods `2026-09`..`2026-12`, each due on the 1st.
  - `generation_is_idempotent`: running `generate` twice adds 0 charges the second time.
  - `missed_months_are_filled_after_downtime`: `generated_through = 2026-09`, today `2026-12-09`. Periods 10, 11 and 12 are added.
  - `price_change_applies_from_its_month_only`: terms 10000 from `2026-09-01` and 12000 from `2026-11-01`. Charges are 10000, 10000, 12000, 12000.
  - `existing_charge_keeps_its_terms`: after charges exist, a new term from `2026-10-01` leaves the existing October charge unchanged.
  - `paused_month_is_not_backfilled_after_resume`: generated through `2026-10`. Paused, then `generate` runs for `2026-11-15`. Then resumed (the Task 4 rule: `generated_through = 2026-11`) and `generate` runs for `2026-12-02`. Periods are 09, 10 and 12 only.
  - `end_date_stops_generation`: end `2026-10-31` gives periods 09 and 10 only.
  - `once_service_charges_on_start_date_only`: with start `2026-12-20` and today `2026-12-09` there is no charge. On `2026-12-20` there is one charge. The next day there is still one.
  - `partner_terms_are_copied`: the charge has `partner_id` and `partner_share` from the term.
- [ ] **Step 2: Run `cargo test --test charges_gen`. Expected: FAIL (missing module).**
- [ ] **Step 3: Implement `charges.rs` and `jobs.rs`.** Month iteration uses `chrono::NaiveDate` with `checked_add_months(Months::new(1))`.
- [ ] **Step 4: Run `cargo test --test charges_gen`. Expected: 9 passed.**
- [ ] **Step 5: Commit** `feat(charges): idempotent monthly and one-time charge generation with hourly job`.

---

### Task 4: Services API

**Files:**
- Create: `src/routes/services.rs`, `tests/services.rs`

**Interfaces:**
- Consumes: `services_where`, `generate_service`, `today()`.
- Produces:
  - `GET /api/services?client_id=` → `[Service]`. `Service` has `id, client_id, client_name, name, frequency, start_date, end_date, status, current: Term, next_charge_date`, plus `terms: [Term]` on detail. A `Term` is `{effective_from, amount, currency, partner_id, partner_name, partner_share}`.
    - The client role gets no `partner_id`, `partner_name`, `partner_share` or `terms` (the fields are absent, not null).
    - `current` is the term in force today.
    - `next_charge_date` is the 1st of the month after `generated_through` for an active monthly service. For an active once service not yet charged it is `start_date`. Otherwise it is null.
  - `GET /api/services/{id}` → `Service` with `terms`.
  - `POST /api/services` `{request_id, client_id, name, frequency, start_date, amount, currency, partner_id?, partner_share?}` → `Service`.
    - Inserts the service and its first term (`effective_from = start_date`), then calls `generate_service`.
    - Audit `service.created`.
  - `POST /api/services/{id}/terms` `{request_id, effective_from, amount, partner_id?, partner_share?}` → `Service`.
    - Currency is copied from the current term, because a service keeps one currency.
    - Audit `service.price_changed`.
  - `POST /api/services/{id}/status` `{request_id, status: "active"|"paused"|"ended"}` → `Service`.
    - Pause and end call `generate_service` first.
    - End sets `end_date = today`.
    - Resume sets `generated_through` to the current month.
    - Changing an ended service returns 409 `service_ended`.
    - Audit `service.paused`, `service.resumed` or `service.ended`.

Validation (422 codes):
- `name_required`.
- `currency_not_selectable`: the currency is not EUR, USD, TRY or GBP.
- `amount_invalid`: the amount is ≤ 0.
- `share_exceeds_amount`.
- `partner_required_for_share`: a share is given without a partner.
- `partner_invalid`: the user is not an active or invited partner.
- `start_must_be_month_start`: a monthly service whose start is not the 1st.
- `effective_from_must_be_month_start`: a monthly service whose term does not start on the 1st.
- `effective_from_before_start`.
- `effective_from_exists`: same as an existing term.
- `client_archived`.

- [ ] **Step 1: Write the failing tests in `tests/services.rs`.**
  - `create_monthly_service_generates_past_months`: start the 1st of the month two months before today. The charges list has 3 rows.
  - `price_change_from_next_month`: POST a term from the next month's 1st. The detail shows 2 terms, `current` is unchanged, and `audit` has `service.price_changed`.
  - `price_change_keeps_currency`: the term body has no currency, and the new term has the service's currency.
  - `pause_then_resume_skips_paused_months`: drive the clock with `generate(tx, date)` from the test, as in Task 3.
  - `ended_service_cannot_resume`: returns 409 `service_ended`.
  - `validation_codes`: one request per 422 code above.
  - `client_never_sees_partner_share`: the client's JSON has no `partner_share` key anywhere (search the serialized string).
  - `services_hidden_from_other_roles`: a partner without a share gets 404 on the detail. A client of another firm gets 404.
- [ ] **Step 2: Run `cargo test --test services`. Expected: FAIL.**
- [ ] **Step 3: Implement `routes/services.rs`.**
- [ ] **Step 4: Run `cargo test --test services`, then the full suite. Expected: green.**
- [ ] **Step 5: Commit** `feat(services): services with append-only price history, pause, resume and end`.

---

### Task 5: Charges, payments and refunds API

**Files:**
- Create: `src/routes/charges.rs`, `tests/charges.rs`

**Interfaces:**
- Consumes: `charges_where`, `charge_status`, `totals`, `today()`.
- Produces:
  - `GET /api/charges?status=&currency=&client_id=` → `{rows: [Charge], remaining: [Total]}`.
    - `status` is one of `open` (the default: not cancelled and remaining > 0), `overdue`, `partial`, `pending`, `paid`, `cancelled` or `all`.
    - `Charge` is `{id, client_id, client_name, service_id, period, description, due_date, amount, currency, net_paid, remaining, status}`. Admins and partners also get `partner_id`, `partner_name` and `partner_share`.
    - Rows are sorted by `due_date` descending.
  - `GET /api/charges/{id}` → `Charge` plus `entries: [{kind: "payment"|"refund", id, payment_id?, date, amount, reason?}]`, sorted by date then `created_at`.
  - `POST /api/charges` `{request_id, client_id, description, amount, currency, due_date}` → `Charge`. This is a manual charge: `service_id` and `period` are NULL and there is no partner. Audit `charge.created`.
  - `POST /api/charges/{id}/cancel` `{request_id}` → `Charge`.
    - 409 `charge_has_payments` when `net_paid > 0`.
    - 409 `charge_cancelled` when already cancelled.
    - Audit `charge.cancelled`.
  - `POST /api/charges/{id}/payments` `{request_id, paid_on, amount}` → `Charge`. Audit `payment.created`.
  - `POST /api/payments/{id}/refunds` `{request_id, refunded_on, amount, reason}` → `Charge`. Audit `refund.created`.
  - `pub fn insert_payment(tx: &Transaction, actor: &Actor, charge_id: &str, paid_on: NaiveDate, amount: i64) -> Result<(), ApiError>`: the insert used by the route, after its pre-check. Trigger errors map to 409.
  - `GET /api/payments?year=` (client role only) → `[{date, kind, amount, currency, description}]`, for the demo's "Ödeme geçmişi".

Validation:
- `date_in_future` (422): `paid_on` or `refunded_on` is after today.
- `amount_invalid` (422).
- `reason_required` (422).
- `exceeds_remaining` (409): from the existing trigger. A pre-check returns the same code.
- `exceeds_payment` (409): from the existing trigger.
- `charge_cancelled` (409): paying a cancelled charge.
- `currency_not_selectable` (422): for a manual charge.

- [ ] **Step 1: Write the failing tests in `tests/charges.rs`.**
  - `pay_partially_then_fully`: a 10000 charge. A 4000 payment gives status `partial` and remaining 6000. A 6000 payment gives `paid`.
  - `overpay_is_409_not_500`: two sequential payments of 6000 on a 10000 charge. The second returns 409 `exceeds_remaining`. Then call `insert_payment` directly (no pre-check, as in a race) with an amount above the remainder, and assert that the result is `ApiError::Conflict("exceeds_remaining")`.
  - `refund_reduces_net_paid_and_needs_reason`: refunding 1000 of a 4000 payment gives net 3000. A refund without a reason returns 422. A refund larger than the unrefunded part returns 409 `exceeds_payment`.
  - `future_dates_are_rejected`: `paid_on` is tomorrow → 422 `date_in_future`.
  - `cancel_only_with_zero_net_paid`: after a payment, cancel returns 409. After a full refund, cancel works.
  - `status_filter_and_remaining_totals`: open charges in EUR and TRY. `remaining` has two entries. `?currency=TRY` filters to one row.
  - `overdue_status`: a charge due yesterday and unpaid shows `overdue`.
  - `repeated_request_id_does_not_double_pay`: the same `request_id` twice creates one payment row.
  - `charges_hidden_from_other_roles`:
    - A partner sees only charges with their `partner_id`, and gets 404 for others.
    - A client sees only their own, and their JSON has no `partner_share` key.
  - `view_as_cannot_pay`: returns 403 `read_only`.
- [ ] **Step 2: Run `cargo test --test charges`. Expected: FAIL.**
- [ ] **Step 3: Implement `routes/charges.rs`.**
- [ ] **Step 4: Run `cargo test --test charges`, then the full suite. Expected: green.**
- [ ] **Step 5: Commit** `feat(charges): manual charges, cancel, payments and refunds with computed status`.

---

### Task 6: Partner ledger API

**Files:**
- Create: `src/domain/partner.rs`, `src/routes/partners.rs`, `tests/partners.rs`

**Interfaces:**
- Consumes: `partner_earning`, `totals`.
- Produces:
  - `pub struct LedgerLine { pub date: NaiveDate, pub kind: LineKind, pub currency: String, pub earning: i64, pub moved: i64, pub client_name: String, pub description: String, pub amount: i64 }`. `LineKind` is `Payment`, `Refund`, `ToPartner` or `ToRoisey`.
    - `earning` is the change in cumulative earning that the entry causes.
    - `moved` is positive for `roisey_to_partner` and negative for `partner_to_roisey`.
  - `pub fn ledger(conn: &Connection, partner_id: &str) -> Result<Vec<LedgerLine>, DbError>`.
    - Walk each non-cancelled charge with `partner_id = p` through its payments and refunds, sorted by date then `created_at`.
    - Keep the cumulative `net_paid`. After each entry, recompute `partner_earning(net, amount, partner_share)` and emit the difference.
    - Then add the partner moves.
    - Sort descending by date.
    - Cancelled charges have `net_paid = 0` by rule and are skipped.
  - `pub struct Balance { currency, earning, paid_out, paid_in, balance }`, where `balance = earning − paid_out + paid_in`.
  - `pub fn balances(lines: &[LedgerLine]) -> Vec<Balance>`, sorted by currency.
  - `GET /api/partners` (admin) → `[{id, name, email, status, clients: [name], balances: [Balance]}]`.
  - `GET /api/partners/{id}` (admin, or the partner themselves) → `{id, name, email, balances, services: [{client_name, name, frequency, amount, currency, partner_share, status}], lines: [LedgerLine]}`.
    - For a partner, any other id returns 404.
    - For a client, the route returns 404.
  - `POST /api/partner-moves` `{request_id, partner_id, direction, moved_on, amount, currency, note?}` (admin) → the partner detail. Audit `partner_move.created`.
    - 422 `date_in_future`.
    - 422 `currency_not_selectable`.
    - 422 `partner_invalid`.

- [ ] **Step 1: Write the failing tests in `tests/partners.rs`.**
  - `earning_follows_payments`: a 10000 charge with partner_share 3000. A 5000 payment gives earning 1500 and balance 1500.
  - `move_to_partner_reduces_balance`: after a 1500 `roisey_to_partner` move, the balance is 0. The UI label then reads "Hesap denk".
  - `refund_after_payout_turns_balance_negative`: a 10000 payment and a 3000 payout, then a 10000 refund. Earning is 0, balance is −3000, and the line for the refund shows earning −3000.
  - `balances_are_per_currency`: an EUR charge and a USD charge give two balances. Neither currency is converted.
  - `ledger_lines_sum_to_balance`: over a mixed scenario, the sum of `earning` and `moved` lines per currency equals the balance.
  - `partner_sees_only_self`: the partner's own id returns 200. Another partner's id returns 404. A client gets 404.
  - `cancelled_charge_contributes_nothing`.
- [ ] **Step 2: Run `cargo test --test partners`. Expected: FAIL.**
- [ ] **Step 3: Implement.**
- [ ] **Step 4: Run `cargo test --test partners`, then the full suite. Expected: green.**
- [ ] **Step 5: Commit** `feat(partners): cumulative partner ledger, balances per currency and partner moves`.

---

### Task 7: Expenses API

**Files:**
- Create: `src/routes/expenses.rs`, `tests/expenses.rs`

**Interfaces:**
- Produces (admin only; other roles get 404 on every route):
  - `GET /api/expenses?month=YYYY-MM` → `{rows: [Expense], month_total: [Total], unpaid_total: [Total]}`. `Expense` is `{id, title, category, client_id, client_name, amount, currency, expense_date, paid, note}`.
  - `POST /api/expenses` `{request_id, title, category, client_id?, amount, currency, expense_date, paid}` → `Expense`. Audit `expense.created`.
  - `POST /api/expenses/{id}/paid` `{request_id}` → `Expense`. Sets `paid = 1` and is idempotent. Audit `expense.paid`.
- Categories are free text: the UI offers the demo list (Altyapı, Yazılım, Ofis, Prodüksiyon, Diğer), and imported legacy categories stay as they are. Validation: `title_required` and `category_required` (422).

- [ ] **Step 1: Write the failing tests in `tests/expenses.rs`.**
  - `create_and_mark_paid`.
  - `month_and_unpaid_totals_per_currency`.
  - `expenses_hidden_from_partner_and_client`: list and write both return 404.
  - `validation_codes`.
- [ ] **Step 2: Run `cargo test --test expenses`. Expected: FAIL.**
- [ ] **Step 3: Implement.**
- [ ] **Step 4: Run `cargo test --test expenses`, then the full suite. Expected: green.**
- [ ] **Step 5: Commit** `feat(expenses): admin expenses with per-currency month and unpaid totals`.

---

### Task 8: Frontend money foundation

**Files:**
- Create: `web/src/money.ts`, `web/src/money.test.ts`, `web/src/api/money.ts`, `web/src/ui/{Kpi,Badge,Seg,Table,Empty,CurrencyLines}.tsx`, `web/src/ui/CurrencyLines.test.tsx`
- Modify: `web/src/styles/components.css` (port any demo classes not yet ported: `.kpis`, `.kpi`, `.bar`, `.seg`, `.tw`, `table.stack`, `.bd.*`, `.summary`, `.svcs`, `.svc`, `.filters`, `.subj`, `.choice`, `.empty`, `.note`)

**Interfaces:**
- Produces:
  - `parseMinor(input: string, exponent: number): bigint | null` and `formatMinor(minor: number | bigint, currency: string, exponent: number): string` (`Intl.NumberFormat("tr-TR", {style: "currency", currency, minimumFractionDigits: exponent, maximumFractionDigits: exponent})`, fed a string built from integer math).
  - `type Total = { currency: string; amount: number }`.
  - `useCurrencies()`, `useClients()`, `useClient(id)`, `useServices(clientId?)`, `useService(id)`, `useCharges(filter)`, `useCharge(id)`, `usePartners()`, `usePartner(id)`, `useExpenses(month)`.
  - `useWrite<TBody, TResult>(method, path, invalidate: string[][])`: a mutation that adds a fresh `request_id` per dialog open. It does not regenerate on retry, so a double click returns the first result.
  - Components that render the demo markup exactly: `<Kpi icon label sub tone bar>{value}</Kpi>`, `<Badge tone>`, `<Seg items value onChange>`, `<Empty icon>`, `<CurrencyLines totals empty>`.

`parseMinor` rules (the demo's `parseMoney`, generalized to the exponent):
- Whitespace is stripped.
- If the input contains `,`, then `.` is a thousands separator and `,` is the decimal separator. Otherwise `.` is the decimal separator.
- More fraction digits than the exponent allows → `null`.
- Negative, empty or zero → `null`.
- The integer arithmetic uses `BigInt`. The result must be ≤ `Number.MAX_SAFE_INTEGER`, else `null`.

- [ ] **Step 1: Write the failing tests in `web/src/money.test.ts`.**

```ts
it.each([
  ["1.234,56", 2, 123456n], ["1234.5", 2, 123450n], ["0,01", 2, 1n],
  ["1.234", 0, 1234n], ["1,234", 3, 1234n], ["12,3456", 2, null],
  ["-5", 2, null], ["0", 2, null], ["", 2, null], ["abc", 2, null],
])("parseMinor(%s, %i) = %s", (s, e, want) => expect(parseMinor(s, e)).toBe(want));

it("formats per exponent without floats", () => {
  expect(formatMinor(123456, "EUR", 2)).toBe("€1.234,56");
  expect(formatMinor(1234, "JPY", 0)).toBe("¥1.234");
});
```

Also add `CurrencyLines.test.tsx`: two totals render two lines, and an empty list renders the `empty` text.

- [ ] **Step 2: Run `npm test`. Expected: FAIL (missing module).**
- [ ] **Step 3: Implement the module, the hooks and the components. Port the CSS from the demo verbatim.**
- [ ] **Step 4: Run `npm run typecheck && npm test`. Expected: green.**
- [ ] **Step 5: Commit** `feat(web): money parsing, API hooks and demo primitives for money pages`.

---

### Task 9: Clients and services pages

**Files:**
- Create: `web/src/pages/clients/{ClientsPage,ClientPage}.tsx`, `web/src/pages/services/{ServicesPage,ServiceDialog,NewServiceDialog}.tsx`, and one test file per page (`*.test.tsx`)
- Modify: `web/src/App.tsx` (routes `/clients`, `/clients/:id`, `/services`), `web/src/i18n/tr.ts`

The pages port the demo's `P.clients`, `P.client` (tabs `ozet`, `hizmet` and `borc` are live; `talep`, `gorev`, `dosya`, `kisi` and `gecmis` render the existing Placeholder), `svcTable`, `P.services` (admin table and client cards), `A.svc`, `A.newService`, `A.newClient`, `A.editClient`, `A.pauseSvc`, `A.resumeSvc` and `A.endSvc`.

- [ ] **Step 1: Write the failing component tests.** Mock `fetch` as in `Settings.test.tsx`.
  - `ClientsPage`: the admin sees the "Yeni müşteri" button, and the partner does not. Two-currency open totals render as two lines.
  - `NewServiceDialog`: a monthly start is snapped to the month's 1st before submit. A share larger than the amount shows "Ortağın payı hizmet tutarını aşamaz" and sends no request.
  - `ServicesPage` (client role): cards show "Sonraki borç" from `next_charge_date`, and no partner text appears.
  - `ServiceDialog`: a price change posts `effective_from` as the 1st of the chosen month.
- [ ] **Step 2: Run `npm test`. Expected: FAIL.**
- [ ] **Step 3: Implement the pages and dialogs.** Dialogs use the existing `Dialog` component. Errors from the API show as a toast with the Turkish message for each code. Map every code from Tasks 2 and 4 in `tr.ts`.
- [ ] **Step 4: Run `npm run typecheck && npm test`. Expected: green.**
- [ ] **Step 5: Commit** `feat(web): clients and services pages`.

---

### Task 10: Charges pages and dialogs

**Files:**
- Create: `web/src/pages/charges/{ChargesPage,ChargeDialog,PayDialog,RefundDialog,NewChargeDialog}.tsx` and tests
- Modify: `web/src/App.tsx` (`/charges`), the `borc` tab in `ClientPage.tsx`, `web/src/i18n/tr.ts`

The pages port the demo's `P.charges` (the admin view with filters and the "toplam kalan" lines; the client view with KPIs, "Borçlar" and "Ödeme geçmişi"), `chargeTable`, `A.charge`, `A.pay`, `A.newPay` (open charges, oldest first), `A.refund`, `A.cancelCharge` and `A.newCharge`. The overdue badge text is `"{n} gün gecikti"`, counted from today in `APP_TIMEZONE`. The server sends `status`, and the UI computes only the day count.

- [ ] **Step 1: Write the failing tests.**
  - `PayDialog`: the amount is prefilled with the remainder, formatted. An input above the remainder shows "Ödeme kalan tutarı aşamaz" and sends no request. A 409 response shows the same toast.
  - `RefundDialog`: a reason is required.
  - `ChargesPage`: filters map to query params, and the remaining totals render one line per currency.
  - `ChargeDialog`: the cancel button shows only when `net_paid == 0` and the actor is an admin.
- [ ] **Step 2: Run `npm test`. Expected: FAIL.**
- [ ] **Step 3: Implement.**
- [ ] **Step 4: Run `npm run typecheck && npm test`. Expected: green.**
- [ ] **Step 5: Commit** `feat(web): charges list, charge detail, payment, refund, cancel and manual charge`.

---

### Task 11: Partners, account and expenses pages

**Files:**
- Create: `web/src/pages/partners/{PartnersPage,PartnerPage,AccountPage,PartnerView,MoveDialog}.tsx`, `web/src/pages/expenses/{ExpensesPage,NewExpenseDialog}.tsx` and tests
- Modify: `web/src/App.tsx` (`/partners`, `/partners/:id`, `/account`, `/expenses`), `web/src/i18n/tr.ts`

The pages port the demo's `P.partners`, `P.partner`, `P.account`, `partnerView` (the balance KPI wording per sign: "Hesap denk" / "Roisey borçlu" / "Ortak borçlu", and for the partner's own view "Roisey size ödeyecek" / "Roisey’e ödenecek"), `A.move`, `P.expenses`, `A.newExpense` and `A.payExpense`. The "Gözünden gör" button reuses the existing view-as API.

- [ ] **Step 1: Write the failing tests.**
  - `PartnerView`: balances 0, +1500 and −3000 render the three wordings, for both admin and own view.
  - `MoveDialog`: posts the `direction` values `roisey_to_partner` and `partner_to_roisey`.
  - `ExpensesPage`: the "Ödendi" button posts to `/paid` and the row turns into the "Ödendi" badge.
- [ ] **Step 2: Run `npm test`. Expected: FAIL.**
- [ ] **Step 3: Implement.**
- [ ] **Step 4: Run `npm run typecheck && npm test`. Expected: green.**
- [ ] **Step 5: Commit** `feat(web): partners, partner account and expenses pages`.

---

### Task 12: End-to-end money flows

**Files:**
- Create: `web/tests/e2e/money.spec.ts`
- Modify: `web/tests/e2e/paths.mjs` (emails for one partner and one client user per project)

The spec creates the partner and client users through the API as the admin (`POST /api/users`). It adds no new CLI command.

- [ ] **Step 1: Write `money.spec.ts`** (desktop and mobile projects).
  1. The admin creates a client, then creates a monthly service with partner P (share 30 %) whose start is two months ago. Three charges appear.
  2. The admin pays one charge in full and the other partially. The statuses read "Ödendi" and "Kısmen ödendi" or "… gün gecikti".
  3. The admin refunds part of the full payment with a reason. Net paid updates.
  4. The admin opens partner P. The balance equals the computed earning, and the ledger shows one line per payment and refund.
  5. The admin records a "Roisey → ortak" move for the full balance. The page reads "Hesap denk".
  6. The admin opens view-as for the client user. "Ödemeler" shows the open balance, and the page text contains no partner name or share. The pay button is absent. Exit view-as.
  7. Contrast check (reuse `contrast.ts`) on `/charges` and `/partners/{id}` in both themes. There are no CSP violations.
- [ ] **Step 2: Run the e2e suite. Expected: the new spec fails at step 1 until Tasks 9–11 are wired; after wiring, all pass.**
- [ ] **Step 3: Run everything:** `cargo fmt --check && cargo clippy --all-targets -- -D warnings && cargo test`, `cd web && npm run typecheck && npm test && npm run build`, then the Playwright suite. Expected: all green.
- [ ] **Step 4: Commit** `test(e2e): money flows across admin, partner and client`.

---

## Rulings made while writing this plan

- A monthly service starts on the 1st of a month, and a monthly price change takes effect on the 1st. The demo does the same (`slice(0,8)+'01'`). Cost if wrong: one validation is relaxed later.
- Resuming a paused service does not create the current month's charge. The next charge comes on the next 1st. The spec says a paused service "borç üretmez", and backfilling would charge for paused time. Cost if wrong: an admin adds a manual charge for that month.
- A partner sees a service when any of its terms names them, and sees a charge when the charge's frozen `partner_id` is theirs. A replaced partner keeps seeing their history and earnings. Cost if wrong: one SQL condition.
- Charge lists are not paginated in this plan. Cost if wrong: add pagination when the imported data proves large.
- Manual charges never carry a partner. The spec's manual charge fields have no partner. Cost if wrong: add a field.
- Expense categories are free text, so imported legacy categories survive. The UI offers the demo's five categories. Cost if wrong: none to data.
