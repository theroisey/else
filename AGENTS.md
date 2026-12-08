# AGENTS.md — Roisey Else (rewrite)

Read `docs/superpowers/specs/2026-12-08-else-rewrite-design.md` before changing behavior.
The spec is binding; plans in `docs/superpowers/plans/` argue from it.

## Workflow
- Every change starts as a GitHub issue, is built on a branch, and lands through a pull
  request that references the issue (`Fixes #N`). Never commit directly to `main`.
- Only the owner merges pull requests. Pushing a branch or opening a PR needs the owner's go-ahead.
- Before every commit run: `cargo fmt --check && cargo clippy --all-targets -- -D warnings && cargo test`
  and `cd web && npm run typecheck && npm test` (CI also runs the Playwright browser tests).
- Write the failing test first (TDD).

## Release
- CI publishes only `ghcr.io/theroisey/else:next-<sha>`.
- Never publish, push or reference a floating `latest` tag until the owner approves cutover.
- `docker-compose.yml` requires `ELSE_TAG`; never give it a default.

## Money (spec §6.1)
- Amounts are `INTEGER` minor units. No floats anywhere in money paths.
- Currencies are never summed together and never converted. Totals are per currency.
- Payments, refunds, partner moves and service price history are append-only.
  Correct with a new record (refund, reverse move, charge cancel), never UPDATE/DELETE.
- Every write form sends a client `request_id` (UUID); a repeated id returns the first result.

## Roles and visibility (spec §4)
- Roles: `admin` (Yönetici), `partner` (Ortak), `client` (Müşteri). Developers are admins.
- Every protected request re-reads session and current role from the DB.
- Visibility is enforced in SQL `WHERE` clauses, never only in the frontend.
- Partners see only services they share and those clients' names; clients see only their firm
  and never the partner share.
- View-as is read-only: the server rejects every write while it is active.

## Audit
- Every successful write records an audit row (actor, action, entity, before/after) in the
  same transaction as the change.

## Email
- Email is sent only for login codes. Never send notifications or other mail to customers.

## Design
- `docs/design/demo.html` is the approved demo and is binding for look and behavior.
- Fonts: Jost + Cormorant Garamond. Icons: Font Awesome free-solid only.

## Data
- Never read, copy, log or commit customer data. Tests use synthetic data only.
- Import from the legacy SQLite is read-only and must reconcile to zero difference.
- Legacy code lives outside this repo at `../else-legacy` (tag `legacy-final`) and
  `../else-legacy-full.bundle`. Use it as reference only.
