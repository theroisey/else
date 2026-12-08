# Else Rewrite — Plan 1: Foundation Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Build a new, running skeleton in the freshly recreated `theroisey/else` repo (empty history): Rust server, SQLite schema, email-code login, sessions/CSRF, users and invites, backup command, React shell with the approved login screen, and a CI that never publishes `latest`.

**Architecture:** One Rust binary (`else`) built with axum + rusqlite. It serves `/api/*` and the built React app from one process. SQLite lives in `DATA_DIR`. The frontend is a Vite React TypeScript app in `web/`. It copies tokens, components and the login illustration from `docs/design/demo.html`.

**Tech Stack:**
- Rust 1.99 (edition 2024): axum 0.8, tokio, rusqlite =0.40.2 (bundled, backup), serde, uuid v4, sha2, rand 0.9, lettre =0.11.23, chrono + chrono-tz, thiserror, tracing, tower-http.
- Frontend: React 19, TypeScript, Vite, TanStack Query 5, React Router, vitest, Playwright, @fontsource/jost, @fontsource/cormorant-garamond, @fortawesome/free-solid-svg-icons.

**Spec:** `docs/superpowers/specs/2026-12-08-else-rewrite-design.md`

**Visual reference:** `docs/design/demo.html` (binding).

### Roadmap (later plans, each written after the previous one ships)

| Plan | Covers spec sections |
|---|---|
| 2 Money | §6: clients, services and terms, charge generation, payments and refunds, partner ledger, expenses |
| 3 Requests | §7: requests, files, in-app notifications, web push |
| 4 Work | §8: tasks, reminders, recurring tasks |
| 5 Surfaces | §9: Today, search, audit view, view-as UI, settings, 5 locales |
| 6 Import | §12: importer, reconciliation report, synthetic legacy DB test |
| 7 Cutover | enabling `latest` after explicit approval, compose and volume switch |

## Global Constraints

- Work on `main` only. No force-push. The owner approved pushing the first commit (Task 1) so the CI guard is live. Every later push needs a new approval.
- Legacy code is not in this repo. It lives at `../else-legacy` (local clone, tag `legacy-final`) and `../else-legacy-full.bundle`. Read it from there for reference only.
- CI must never publish `ghcr.io/theroisey/else:latest` in this plan. Dev images are tagged `next-<full sha>` only.
- Money is an `INTEGER` in minor units. Never use floats.
- Email is sent only for login codes. No other mail of any kind.
- Roles are exactly `admin`, `partner` and `client`. UI labels are Yönetici, Ortak and Müşteri.
- Every protected request re-reads the session and the user (status, role) from the DB.
- Every write needs both of these:
  - an `X-CSRF` header equal to the session's csrf value;
  - an `Origin` header exactly equal to `PUBLIC_ORIGIN`.
- View-as sessions reject every write with 403 `read_only`.
- SQLite settings:
  - `STRICT` tables, `foreign_keys=ON`, `journal_mode=WAL`, `synchronous=FULL`, `busy_timeout=5000`.
  - Migrations are append-only, numbered files.
- Audit rows are written in the same transaction as the change. They never contain free text, codes or file contents. Reads write no audit.
- Frontend rules:
  - Only the free-solid Font Awesome style. Replace the demo's single `fa-regular fa-bell` with solid `faBell`.
  - Fonts are self-hosted from @fontsource. No remote font or icon CDNs.
  - CSP: no inline script and no eval.
- Animations must not replay on re-render. They run only when a new page key mounts. `prefers-reduced-motion` disables them and the content stays visible.
- Contrast: text ≥ 4.5 and icons ≥ 3, in both themes.
- Code-entry and generic auth answers must not reveal whether an email exists.

## Review Focus

1. **Unknown or disabled email asks for a code.** Expected: the same 200 response as a real user, no mail sent, and no timing branch big enough to measure. Test in Task 4: `request_code_for_unknown_email_is_indistinguishable`.
2. **Code reuse after a successful login, and a correct code after 5 wrong tries.** Both must fail. Tests in Task 4: `code_is_single_use` and `fifth_wrong_attempt_burns_challenge`.
3. **User disabled while logged in.** Their next request must return 401 and the session row must be deleted. Test in Task 5: `disabled_user_session_is_rejected`.
4. **Write with a missing or foreign `Origin`, or a stale CSRF after re-login.** Expected: 403. Test in Task 3: `write_requires_exact_origin_and_session_csrf`.
5. **Server restart against an already-migrated DB, or a DB whose applied migration file changed.**
   - Restart: no re-apply, the server starts.
   - Changed file: the server refuses to start with `migration_checksum_mismatch`.
   - Test in Task 2: `changed_applied_migration_is_refused`.

---

### Task 1: Skeleton, CI guard

**Files:**
- Existing: `LICENSE`, `rust-toolchain.toml`, `docs/` (fresh `git init`, remote `origin` = `git@github.com:theroisey/else.git`)
- Create:
  - `Cargo.toml` (package `roisey-else`, binary `else`, `src/main.rs`)
  - `src/main.rs`
  - `web/` (Vite React TS: `package.json`, `vite.config.ts`, `tsconfig.json`, `index.html`, `src/main.tsx`)
  - `Dockerfile`
  - `docker-compose.yml`
  - `.github/workflows/ci.yml`
  - `AGENTS.md`
  - `README.md`
  - `.gitignore`
  - `.dockerignore`

**Interfaces:**
- Produces:
  - `else serve` listens on `HTTP_ADDRESS` (default `0.0.0.0:8080`).
  - `GET /health` returns `200 ok`.
  - The server serves `WEB_DIR` (default `/app/web`) with SPA fallback to `index.html`.

- [ ] **Step 1: Confirm a clean start.**
  Run: `git log 2>&1 | head -1; ls -A`
  Expected: "does not have any commits yet"; the listing shows only `.git`, `LICENSE`, `docs`, `rust-toolchain.toml`.

- [ ] **Step 2: (no legacy removal needed — repo was recreated empty).**

- [ ] **Step 3: Write `Cargo.toml` and `src/main.rs`.**
  - CLI subcommands parsed by hand from `std::env::args`: `serve`, `health`, `backup <dest>`, `create-admin --email <e> --name <n>`, `import`. Unimplemented subcommands exit with code 2 and the message `not implemented`.
  - `serve` builds an axum `Router` with `/health` and the static fallback (`tower_http::services::ServeDir` + `ServeFile` fallback).
  - `health` performs `GET http://127.0.0.1:<port>/health` over a plain TCP socket and exits 0 on `200`.

- [ ] **Step 4: Write the test `health_returns_ok`.**
  File: `tests/health.rs`. It calls `else::app::router(state)` with `tower::ServiceExt::oneshot` and asserts status 200 and body `ok`. Create `src/lib.rs` exposing `pub mod app;` so integration tests can reach the router.
  Run: `cargo test health_returns_ok`
  Expected: PASS.

- [ ] **Step 5: Scaffold `web/`.**
  - Create it with the Vite React-TS template, pinned dependency versions, and `npm ci`-able.
  - Scripts: `dev`, `build`, `typecheck` (`tsc --noEmit`), `test` (`vitest run`), `e2e` (`playwright test`).
  - `src/main.tsx` renders `<div id="app">Else</div>`.
  - Run: `cd web && npm install && npm run typecheck && npm run build`
  - Expected: `web/dist/index.html` exists.

- [ ] **Step 6: Write the `Dockerfile` (multi-stage).**
  - Stage `web`: `node:24` image, `npm ci && npm run build`.
  - Stage `server`: `rust:1.99` image with musl target, `cargo build --release --target x86_64-unknown-linux-musl`.
  - Final stage: `FROM scratch`.
    - Copy the binary to `/else`, `web/dist` to `/app/web`, and the CA bundle.
    - `USER 65532:65532`, `VOLUME /data`.
    - `ENV DATA_DIR=/data WEB_DIR=/app/web HTTP_ADDRESS=0.0.0.0:8080`.
    - `HEALTHCHECK CMD ["/else","health"]`, `ENTRYPOINT ["/else"]`, `CMD ["serve"]`.

- [ ] **Step 7: Write `docker-compose.yml`.**
  - Service `else`, image `ghcr.io/theroisey/else:${ELSE_TAG:?set ELSE_TAG}`.
  - Volume `else_next_data:/data`, port `127.0.0.1:${APP_PORT:-8080}:8080`.
  - Container hardening: `read_only: true`, tmpfs `/tmp`, `cap_drop: [ALL]`, `no-new-privileges`.
  - Env: `PUBLIC_ORIGIN`, `COOKIE_SECURE`, `APP_TIMEZONE`, and the `SMTP_*` variables from Task 4.
  - Never default the image tag to `latest`.

- [ ] **Step 8: Write `.github/workflows/ci.yml`.**
  - Triggers: `pull_request` and `push` to `main`.
  - Job `test`:
    - `cargo fmt --check`, `cargo clippy -- -D warnings`, `cargo test`.
    - `cd web && npm ci && npm run typecheck && npm test && npm run build`.
  - Job `image` (needs `test`):
    - `docker build`.
    - On push to `main` only: log in to GHCR and push `ghcr.io/theroisey/else:next-${{ github.sha }}`.
    - No step anywhere may reference the `latest` tag.
    - Add a guard step: `! grep -n ':latest' .github/workflows/ci.yml docker-compose.yml`.
  - Pin actions by full commit SHA. Copy the SHAs from `../else-legacy/.github/workflows/ci.yml`.

- [ ] **Step 9: Write `AGENTS.md` (≤ 60 lines) and `README.md`.**
  - `AGENTS.md` contents:
    - main only;
    - no `latest` publish until owner approval;
    - money rules (§6.1);
    - roles and visibility (§4);
    - audit rule;
    - email-only-for-codes;
    - demo is binding;
    - run `cargo test` and `npm test` before commit;
    - never touch customer data;
    - the legacy code lives at `../else-legacy` (tag `legacy-final`), outside this repo.
  - `README.md`: what Else is, `docker compose` usage with `ELSE_TAG`, env table, `else backup`.

- [ ] **Step 10: Verify locally.**
  Run: `cargo fmt --check && cargo clippy -- -D warnings && cargo test && docker build -t else:local . && docker run --rm -d -p 127.0.0.1:18080:8080 --name else-t else:local && sleep 2 && curl -fsS 127.0.0.1:18080/health; docker rm -f else-t`
  Expected: `ok`.

- [ ] **Step 11: Commit and push** (approved by the owner for this commit).
  ```bash
  git add -A
  git commit -m "chore: rewrite skeleton; CI publishes next-<sha> only"
  git push -u origin main
  ```
  Then confirm with `gh run watch` that the CI run passes and pushes only `next-<sha>`.

---

### Task 2: Config, database, migrations, full schema

**Files:**
- Create:
  - `src/config.rs`
  - `src/db/mod.rs`
  - `src/db/migrate.rs`
  - `migrations/0001_init.sql`
  - `tests/db.rs`

**Interfaces:**
- Produces:
  - `Config::from_env() -> Result<Config, ConfigError>`. Fields:
    - `http_address: SocketAddr`, `data_dir: PathBuf`, `web_dir: PathBuf`;
    - `public_origin: String` (must parse as an `http(s)` origin with no path);
    - `cookie_secure: bool` (default true);
    - `timezone: chrono_tz::Tz` (default `Europe/Istanbul`);
    - `smtp: Option<SmtpConfig>`.
  - `Db::open(path: &Path) -> Result<Db>`: sets the pragmas from Global Constraints and runs migrations.
  - `Db::write<T>(&self, f: impl FnOnce(&Transaction) -> Result<T>) -> Result<T>`: runs on a single writer connection inside a `BEGIN IMMEDIATE` transaction, through `tokio::task::spawn_blocking`.
  - `Db::read<T>(&self, f: impl FnOnce(&Connection) -> Result<T>) -> Result<T>`: uses a pool of 4 read connections.
  - Table `schema_migrations(version INTEGER PK, name TEXT, sha256 TEXT, applied_at TEXT)`.

- [ ] **Step 1: Write the failing tests in `tests/db.rs`.**
  - `fresh_db_applies_all_migrations`: open a tempdir DB, then assert:
    - `schema_migrations` has version 1;
    - `PRAGMA journal_mode` = `wal`, `PRAGMA foreign_keys` = 1, `PRAGMA synchronous` = 2.
  - `reopen_does_not_reapply`: open twice; the second open succeeds and the row count is still 1.
  - `changed_applied_migration_is_refused`: insert a `schema_migrations` row whose sha256 differs. `Db::open` must return an error whose `to_string()` contains `migration_checksum_mismatch`.
  - `payments_are_append_only`: insert the client, service, terms, charge and payment rows. Then:
    - `UPDATE payments` → error containing `append_only`;
    - `DELETE FROM payments` → the same error.
  - `payment_cannot_exceed_remaining`: charge with amount 1000, insert a payment of 600 (ok), then another of 401 → error containing `exceeds_remaining`.
  - `refund_cannot_exceed_payment`: payment 600, refund 600 (ok), then refund 1 → error containing `exceeds_payment`.

  Run: `cargo test --test db`. Expected: FAIL (module missing).

- [ ] **Step 2: Write `migrations/0001_init.sql`.**
  - Create every table in spec §11 exactly as named. Use `STRICT`, `TEXT` UUID ids, ISO-8601 `TEXT` timestamps (UTC) and `TEXT` dates (`YYYY-MM-DD`).
  - Seed `currencies`: `EUR 2, USD 2, TRY 2, GBP 2, JPY 0, KWD 3`.
  - CHECK constraints:
    - `users.role IN ('admin','partner','client')`;
    - `(role='client') = (client_id IS NOT NULL)`;
    - `status IN ('invited','active','disabled')`;
    - `amount > 0` on charges, payments, refunds, partner_moves and expenses;
    - `0 <= partner_share <= amount` on service_terms and charges;
    - `partner_id IS NOT NULL OR partner_share = 0`;
    - `frequency IN ('once','monthly')`;
    - `requests.target IN ('dev','partner')`;
    - `requests.status IN ('new','review','working','info','approval','done','cancelled')`;
    - `partner_moves.direction IN ('roisey_to_partner','partner_to_roisey')`.
  - Unique indexes:
    - `charges(service_id, period) WHERE service_id IS NOT NULL`;
    - `requests(number)`;
    - `users(email COLLATE NOCASE)`.
  - Triggers:
    - `BEFORE UPDATE` and `BEFORE DELETE` on `payments`, `refunds`, `partner_moves` and `service_terms`: `RAISE(ABORT,'append_only')`.
    - Payment insert guard: `RAISE(ABORT,'exceeds_remaining')` when amount > charge.amount − net paid.
    - Refund guard: `RAISE(ABORT,'exceeds_payment')` when amount > payment.amount − sum(refunds of that payment).
    - Charge cancel guard: `RAISE(ABORT,'charge_has_payments')` when `cancelled_at` is set while net paid > 0.
  - Add the remaining tables: `settings`, `idempotency`, `audit`, `notifications`, `push_subscriptions`, `otp_challenges` and `sessions`. Columns are as in §11.
  - `sessions` also gets `last_seen_at` and `created_at`.
  - `otp_challenges` also gets `user_id NULL`, `ip TEXT`, `created_at`, `consumed_at NULL`.

- [ ] **Step 3: Implement `config.rs`, `db/mod.rs` and `db/migrate.rs`.**
  - Migrations are embedded with `include_str!` in a static ordered list `&[(1, "0001_init.sql", SQL)]`.
  - Checksum: sha256 of the file bytes, hex-encoded.
  - Apply each pending migration in its own `IMMEDIATE` transaction together with its `schema_migrations` row.

- [ ] **Step 4: Run the tests.**
  Run: `cargo test --test db`. Expected: all PASS.

- [ ] **Step 5: Commit.**
  `git commit -m "feat(db): add config, SQLite setup, migration runner and initial schema"`

---

### Task 3: App state, errors, sessions, CSRF/Origin guard, audit, idempotency

**Files:**
- Create:
  - `src/app.rs`
  - `src/error.rs`
  - `src/auth/mod.rs`
  - `src/auth/session.rs`
  - `src/audit.rs`
  - `src/idempotency.rs`
  - `tests/guard.rs`
  - `tests/support/mod.rs`

**Interfaces:**
- Consumes: `Db`, `Config` (Task 2).
- Produces:
  - `AppState { db: Db, config: Arc<Config>, mailer: Arc<dyn Mailer> }`. `Mailer` is defined in Task 4; until then use a placeholder trait in `src/auth/mod.rs`.
  - `ApiError` with variants that map to HTTP status and a fixed JSON body `{"error":"<code>"}`:
    - `Unauthorized` 401 `unauthorized`;
    - `Forbidden` 403 `forbidden`;
    - `ReadOnly` 403 `read_only`;
    - `BadOrigin` 403 `bad_origin`;
    - `BadCsrf` 403 `bad_csrf`;
    - `NotFound` 404 `not_found`;
    - `Invalid(&'static str)` 422 `<code>`;
    - `Conflict(&'static str)` 409 `<code>`;
    - `RateLimited` 429 `rate_limited`;
    - `Internal` 500 `internal`.
    - Raw error text is never sent to the client. It is only logged at `error` level with no PII.
  - Extractor `Actor`, built from the cookie `else_session`:
    - Fields: `user_id`, `role: Role`, `client_id: Option<String>`, `session_id`, `csrf`, and `view_as: Option<ViewAs { user_id, role, client_id }>`.
    - `Actor::effective()` returns the view-as identity when present.
    - Rejects missing, expired or unknown sessions and non-active users with 401. A disabled user's session row is deleted.
  - Extractor `Writer` = `Actor` plus three checks:
    - `Origin` header == `config.public_origin`, else `BadOrigin`;
    - `X-CSRF` header == session csrf, compared in constant time, else `BadCsrf`;
    - `view_as.is_none()`, else `ReadOnly`.
  - `session::create(tx, user_id) -> (token: String, csrf: String)`:
    - The token is 32 random bytes as base64url. The DB stores only its sha256.
    - Expiry is 30 days from now, and slides to 30 days on use when more than 1 day has passed since `last_seen_at`.
  - `audit::record(tx, actor: &Actor, action: &'static str, entity: &'static str, entity_id: &str)`.
  - `idempotency::run(tx, user_id, request_id: Uuid, f) -> Result<Json>`:
    - On a `request_id` hit, return the stored response.
    - Otherwise run `f` and store its response.
  - Test helpers in `tests/support`:
    - `test_app() -> (Router, AppState, TempDir)`;
    - `login_as(state, role, client_id) -> (cookie, csrf)`, which creates the user and session directly in the DB;
    - `ORIGIN` const `http://test.local`.

- [ ] **Step 1: Write the failing tests in `tests/guard.rs`.**
  Each test hits a temporary test-only route `POST /api/_echo` (registered only under `#[cfg(test)]`, or through a `test_routes()` helper exported for tests) and a `GET /api/_whoami` route.
  - `no_cookie_is_401`.
  - `write_requires_exact_origin_and_session_csrf`:
    - missing Origin → 403 `bad_origin`;
    - Origin `http://evil.local` → 403 `bad_origin`;
    - correct Origin with the CSRF of another session → 403 `bad_csrf`;
    - correct pair → 200.
  - `view_as_session_cannot_write`: set `sessions.view_as_user_id`, then POST → 403 `read_only`; GET whoami returns the viewed user's role.
  - `expired_session_is_401`.
  - `idempotent_request_returns_first_response`: the same `request_id` posted twice gives an identical body, and the handler counter increments once.

  Run: `cargo test --test guard`. Expected: FAIL.

- [ ] **Step 2: Implement the files listed above** to the interfaces.
  Use `subtle::ConstantTimeEq` (add the `subtle` dependency) for the CSRF compare.

- [ ] **Step 3: Run the tests.**
  Run: `cargo test --test guard`. Expected: PASS.

- [ ] **Step 4: Commit.**
  `git commit -m "feat(auth): sessions, CSRF and origin guard, audit and idempotency helpers"`

---

### Task 4: Email-code login

**Files:**
- Create:
  - `src/auth/otp.rs`
  - `src/auth/mailer.rs`
  - `src/routes/auth.rs`
  - `tests/otp.rs`
- Modify: `src/app.rs` (routes), `src/main.rs` (`create-admin`)

**Interfaces:**
- Consumes: `Db`, `session::create`, `ApiError`, `Actor`.
- Produces:
  - `trait Mailer: Send + Sync { async fn send_code(&self, to: &str, code: &str, locale: &str) -> Result<()>; }`
    - `SmtpMailer` uses lettre with SMTP config from these env vars: `SMTP_HOST`, `SMTP_PORT`, `SMTP_USERNAME`, `SMTP_PASSWORD` or `SMTP_PASSWORD_FILE`, `SMTP_FROM`, `SMTP_SECURITY` = `starttls|tls|none`.
    - `LogMailer` is used only when `SMTP_HOST` is unset and `ELSE_DEV=1`. It logs `code sent` without the code. Tests use `MemoryMailer`, which stores `(to, code)` in a `Mutex<Vec<_>>`.
  - `POST /api/auth/code {email}` → always 200 `{}`.
  - `POST /api/auth/verify {email, code}`:
    - 200 sets the cookie `else_session` (`HttpOnly; SameSite=Lax; Path=/; Max-Age=2592000`, plus `Secure` when `cookie_secure`) and returns `{csrf}`;
    - otherwise 422 `invalid_code`.
  - `POST /api/auth/logout` (Writer): deletes the session and clears the cookie.
  - Rules:
    - Codes are 6 digits, valid for 600 s, with at most 5 attempts per challenge.
    - Sending: 60 s cooldown per email, at most 5 per hour per email, at most 30 per hour per IP.
    - Stored value: `sha256(server_secret ‖ challenge_id ‖ code)`. `server_secret` is 32 random bytes kept in `settings('otp_secret')`, created on first start.
    - On verify, an `invited` user becomes `active`.
  - `else create-admin --email E --name N`:
    - Inserts an active admin.
    - Refuses with exit code 1 when any admin exists, unless `--force` is given.

- [ ] **Step 1: Write the failing tests in `tests/otp.rs`** (all with `MemoryMailer`).
  - `known_user_receives_code_and_logs_in`: request, read the code from the mailer, verify → 200; the cookie is set; whoami returns 200.
  - `request_code_for_unknown_email_is_indistinguishable`: unknown email → 200 `{}`, and the mailer stays empty. A disabled user's email gets the same result.
  - `code_is_single_use`: verify twice with the same code; the second → 422 `invalid_code`.
  - `fifth_wrong_attempt_burns_challenge`: send 5 wrong codes, then the correct one → 422.
  - `expired_code_rejected`: set the challenge `created_at` to 601 s ago → 422.
  - `cooldown_and_hourly_limits`: a second request within 60 s → 200 `{}`, but the mailer still has 1 entry. The 6th request in an hour (with the cooldown faked) does not send.
  - `invited_user_becomes_active_on_first_login`.
  - `logout_deletes_session`.

  Run: `cargo test --test otp`. Expected: FAIL.

- [ ] **Step 2: Implement `otp.rs`, `mailer.rs`, the routes and `create-admin`.**
  - Generate codes with `rand::rngs::OsRng`, uniform in 0..1_000_000, zero-padded.
  - Look up the user and update the challenge in one write transaction.
  - Mail sending happens after the transaction commits, outside it.

- [ ] **Step 3: Run the tests.**
  Run: `cargo test --test otp`. Expected: PASS.

- [ ] **Step 4: Commit.**
  `git commit -m "feat(auth): email one-time code login, logout and create-admin"`

---

### Task 5: Users, invites, /me, view-as

**Files:**
- Create:
  - `src/routes/users.rs`
  - `src/routes/me.rs`
  - `src/domain/visibility.rs` (start of the per-role filter helpers)
  - `tests/users.rs`

**Interfaces:**
- Consumes: `Actor`, `Writer`, `audit::record`, `idempotency::run`.
- Produces:
  - `GET /api/me` returns:
    ```
    {id, name, email, role, client_id, client_name?, locale, theme, csrf,
     view_as: null | {id, name, role}}
    ```
  - `PATCH /api/me {locale?, theme?}`:
    - `locale` ∈ `tr|en|ro|de|fr`;
    - `theme` ∈ `system|light|dark`.
  - `GET /api/users` (admin only): ordered by role, then name.
  - `POST /api/users {request_id, name, email, role, client_id?}` (admin only):
    - creates the user as `invited`;
    - 409 `email_taken`;
    - 422 `client_required` or `client_not_allowed`;
    - audit `user.invited`.
  - `PATCH /api/users/:id {name?, status?}` (admin only):
    - `status` ∈ `active|disabled`;
    - disabling deletes all of that user's sessions;
    - an admin cannot disable themselves (422 `cannot_disable_self`);
    - audit `user.updated` or `user.disabled`.
  - `POST /api/view-as {user_id}` (admin, Writer): sets `view_as_user_id` on the current session. Viewing another admin → 422 `cannot_view_admin`. Audit `view_as.started`.
  - `DELETE /api/view-as`: allowed while in view-as mode. This is the single write exempt from `ReadOnly`, so use a dedicated extractor that still checks Origin and CSRF.
  - `visibility::Role` enum and `visibility::require_admin(&Actor) -> Result<(), ApiError>` (checks `effective()` too).
  - Clients do not exist until Plan 2. For now `client_id` must reference a row in `clients`, which tests insert directly.

- [ ] **Step 1: Write the failing tests in `tests/users.rs`.**
  - `admin_invites_partner_and_client`.
  - `non_admin_cannot_list_or_invite`: partner and client each get 403.
  - `email_unique_case_insensitive`: inviting `A@x.com` after `a@x.com` → 409 `email_taken`.
  - `client_role_requires_client_id` and `partner_cannot_have_client_id`.
  - `disabled_user_session_is_rejected`: the user logs in, the admin disables them, the user's next GET → 401, and the sessions row count is 0.
  - `cannot_disable_self`.
  - `view_as_reads_as_target_and_blocks_writes`: whoami shows the partner; `PATCH /api/me` → 403 `read_only`; `DELETE /api/view-as` → 200; after that, writes work again.
  - `writes_leave_audit_rows`: inviting creates exactly one audit row with action `user.invited`, and the row contains no email text.

  Run: `cargo test --test users`. Expected: FAIL.

- [ ] **Step 2: Implement** the files listed above.

- [ ] **Step 3: Run the tests.**
  Run: `cargo test`. Expected: all PASS.

- [ ] **Step 4: Commit.**
  `git commit -m "feat(users): invites, profile, status changes and read-only view-as"`

---

### Task 6: Backup command

**Files:**
- Create: `src/backup.rs`, `tests/backup.rs`
- Modify: `src/main.rs`

**Interfaces:**
- Produces:
  - `backup::run(data_dir: &Path, dest: &Path) -> Result<()>`.
  - It creates `dest/else-<UTC yyyymmddTHHMMSS>/` containing:
    - `else.db`, written with the rusqlite online backup API in steps of 1000 pages;
    - a `files/` tree copy;
    - `SHA256SUMS`.
  - It refuses with `destination_exists` when the target directory already exists.
  - CLI: `else backup <dest>`.

- [ ] **Step 1: Write the failing test `backup_copies_db_and_files`.**
  - Create a DB with one user and a file `files/ab/abcd…`, then run backup.
  - Assert:
    - the copied DB opens and contains the user;
    - the file bytes are equal;
    - `SHA256SUMS` lists both files;
    - a second run into the same timestamped directory → error `destination_exists`.

- [ ] **Step 2: Implement.**
  Run: `cargo test --test backup`. Expected: PASS.

- [ ] **Step 3: Commit.**
  `git commit -m "feat: online backup command"`

---

### Task 7: Frontend foundation — tokens, components, login, shell

**Files:**
- Create:
  - `web/src/styles/tokens.css`, `web/src/styles/base.css`, `web/src/styles/components.css`. Port these from the demo `<style>`; keep the selectors' visual results identical.
  - `web/src/api/client.ts`
  - `web/src/auth/LoginPage.tsx`
  - `web/src/auth/LoginArt.tsx` (port of the demo's `artSvg()` shield illustration and `LP` logo path)
  - `web/src/shell/Shell.tsx`, `web/src/shell/nav.ts`, `web/src/shell/Splash.tsx`
  - `web/src/ui/Select.tsx` (port of the demo dropdown)
  - `web/src/ui/Dialog.tsx`, `web/src/ui/Button.tsx`, `web/src/ui/Toast.tsx`
  - `web/src/i18n/index.ts`, `web/src/i18n/tr.ts` (other locales come in Plan 5)
  - `web/src/theme.ts`
  - `web/src/App.tsx`
  - `web/tests/e2e/login.spec.ts`
  - `web/src/ui/Select.test.tsx`

**Interfaces:**
- Consumes: `/api/auth/code`, `/api/auth/verify`, `/api/auth/logout`, `/api/me` (Tasks 4 and 5).
- Produces:
  - `api<T>(method, path, body?) -> Promise<T>`:
    - adds `X-CSRF` from the in-memory `me.csrf` on non-GET requests;
    - sends `credentials: 'same-origin'`;
    - throws `ApiError {status, code}`.
    - The CSRF value is never persisted to localStorage.
  - `useMe()` TanStack query with key `['me']`.
  - `<Shell>` renders the demo sidebar, topbar and mobile bottom nav from `nav.ts`.
    - `nav.ts` has exactly the demo's `NAV` per role.
    - Destinations not built yet render a placeholder page that shows only the page title. No fake data.
  - `<Select>` props: `{name, value, options: {value,label,disabled?}[], onChange(value)}`.
    - Keyboard: ArrowUp, ArrowDown, Home, End, Enter, Space, Esc and type-ahead (`tr` locale lower-case).
    - Gold diamond only on the selected option. Hover changes only the background.
    - Opens upward when below-space < list height.
  - Theme:
    - `theme.ts` sets `document.documentElement.dataset.theme` from `me.theme` or the system setting.
    - The bootstrap runs from a static `/theme.js` file, not an inline script, so CSP stays strict.
  - Page-enter animation runs only when the route key changes. The `anim` class goes on the app root, as in the demo fix.

- [ ] **Step 1: Write the failing test `Select.test.tsx`.**
  It renders 3 options and asserts:
  - ArrowDown + Enter calls `onChange` with the second value;
  - Esc closes without a change;
  - a hovered option gets class `hi`;
  - only `[aria-selected=true]` shows the diamond, via the class `sel` (assert class names, not CSS).

  Run: `cd web && npm test`. Expected: FAIL.

- [ ] **Step 2: Port the tokens, base and component CSS** from `docs/design/demo.html`.
  - Light and dark tokens must be identical to the demo, including `--frame:#183126`, `--frame2:#1f3b2f`, `--frame-line:#2f5042` (light) and the dark `--pri-ring:#5a4519`.
  - Fonts come from @fontsource imports, Jost 300–600 and Cormorant Garamond 500/600/700 plus italics 400/500.

- [ ] **Step 3: Implement the components, LoginPage and Shell** to match the demo pixel-for-pixel at 1440×1000 and 390×844.
  - LoginPage is a two-step form: email, then code.
  - Errors show generic text: "Kod hatalı veya süresi doldu."

- [ ] **Step 4: Run the unit tests and build.**
  Run: `npm run typecheck && npm test && npm run build`. Expected: PASS.

- [ ] **Step 5: Write `login.spec.ts`** (Playwright).
  - It starts the real binary with `ELSE_DEV=1` and a temporary `DATA_DIR`. It seeds an admin with `create-admin` and reads the code through a test-only env `ELSE_TEST_CODE_FILE`: the `LogMailer` writes the last code there only when `ELSE_DEV=1`.
  - It logs in, asserts the sidebar shows `Bugün` and the brand `ELSE`, toggles the theme to dark, and asserts `html[data-theme=dark]`.
  - It also runs the demo's contrast walker (ported to `web/tests/e2e/contrast.ts`) on the login and shell pages in both themes. The expected result is no failures: text ≥ 4.5, icons ≥ 3.

  Run: `npm run e2e`. Expected: PASS.

- [ ] **Step 6: Add the CSP header** in the Rust static handler:
  `default-src 'self'; img-src 'self' data:; style-src 'self'; script-src 'self'; connect-src 'self'; frame-ancestors 'none'; base-uri 'none'; form-action 'self'`

  Add `X-Content-Type-Options: nosniff` and `Referrer-Policy: same-origin`. Re-run the e2e tests. Expected: PASS, with no CSP violations in the console. The test fails on any `securitypolicyviolation` event.

- [ ] **Step 7: Commit and push.**
  ```bash
  git add -A && git commit -m "feat(web): design tokens, components, login and app shell from approved demo"
  ```
  Ask the owner before pushing. Their push approval covered only Task 1's commit.
