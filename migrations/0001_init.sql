-- Roisey Else initial schema (spec §11). Append-only: never edit after release.
-- Ids are TEXT UUIDs. Timestamps are ISO-8601 UTC TEXT. Dates are TEXT YYYY-MM-DD.
-- Money is INTEGER minor units; currencies are never mixed.

CREATE TABLE currencies (
    code     TEXT PRIMARY KEY,
    exponent INTEGER NOT NULL CHECK (exponent BETWEEN 0 AND 4)
) STRICT;
INSERT INTO currencies(code, exponent) VALUES
    ('EUR', 2), ('USD', 2), ('TRY', 2), ('GBP', 2), ('JPY', 0), ('KWD', 3);

CREATE TABLE settings (
    key   TEXT PRIMARY KEY,
    value TEXT NOT NULL
) STRICT;

CREATE TABLE clients (
    id          TEXT PRIMARY KEY,
    name        TEXT NOT NULL CHECK (length(trim(name)) > 0),
    archived_at TEXT,
    created_at  TEXT NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%SZ', 'now'))
) STRICT;

CREATE TABLE users (
    id         TEXT PRIMARY KEY,
    email      TEXT NOT NULL CHECK (email = lower(trim(email)) AND instr(email, '@') > 1),
    name       TEXT NOT NULL,
    role       TEXT NOT NULL CHECK (role IN ('admin', 'partner', 'client')),
    client_id  TEXT REFERENCES clients(id),
    status     TEXT NOT NULL DEFAULT 'invited' CHECK (status IN ('invited', 'active', 'disabled')),
    locale     TEXT NOT NULL DEFAULT 'tr' CHECK (locale IN ('tr', 'en', 'ro', 'de', 'fr')),
    theme      TEXT NOT NULL DEFAULT 'system' CHECK (theme IN ('system', 'light', 'dark')),
    created_at TEXT NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%SZ', 'now')),
    CHECK ((role = 'client') = (client_id IS NOT NULL))
) STRICT;
CREATE UNIQUE INDEX users_email ON users(email COLLATE NOCASE);
CREATE INDEX users_client ON users(client_id);

CREATE TABLE sessions (
    id              TEXT PRIMARY KEY,
    user_id         TEXT NOT NULL REFERENCES users(id) ON DELETE CASCADE,
    token_hash      TEXT NOT NULL UNIQUE,
    csrf            TEXT NOT NULL,
    view_as_user_id TEXT REFERENCES users(id) ON DELETE SET NULL,
    expires_at      TEXT NOT NULL,
    last_seen_at    TEXT NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%SZ', 'now')),
    created_at      TEXT NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%SZ', 'now'))
) STRICT;
CREATE INDEX sessions_user ON sessions(user_id);

CREATE TABLE otp_challenges (
    id          TEXT PRIMARY KEY,
    email       TEXT NOT NULL,
    user_id     TEXT REFERENCES users(id) ON DELETE CASCADE,
    code_hash   TEXT NOT NULL,
    attempts    INTEGER NOT NULL DEFAULT 0 CHECK (attempts >= 0),
    ip          TEXT,
    expires_at  TEXT NOT NULL,
    consumed_at TEXT,
    created_at  TEXT NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%SZ', 'now'))
) STRICT;
CREATE INDEX otp_email ON otp_challenges(email, created_at);
CREATE INDEX otp_ip ON otp_challenges(ip, created_at);

CREATE TABLE services (
    id         TEXT PRIMARY KEY,
    client_id  TEXT NOT NULL REFERENCES clients(id),
    name       TEXT NOT NULL CHECK (length(trim(name)) > 0),
    frequency  TEXT NOT NULL CHECK (frequency IN ('once', 'monthly')),
    start_date TEXT NOT NULL,
    end_date   TEXT,
    status     TEXT NOT NULL DEFAULT 'active' CHECK (status IN ('active', 'paused', 'ended')),
    created_at TEXT NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%SZ', 'now')),
    CHECK (end_date IS NULL OR end_date >= start_date)
) STRICT;
CREATE INDEX services_client ON services(client_id);

CREATE TABLE service_terms (
    id             TEXT PRIMARY KEY,
    service_id     TEXT NOT NULL REFERENCES services(id),
    effective_from TEXT NOT NULL,
    amount         INTEGER NOT NULL CHECK (amount > 0),
    currency       TEXT NOT NULL REFERENCES currencies(code),
    partner_id     TEXT REFERENCES users(id),
    partner_share  INTEGER NOT NULL DEFAULT 0 CHECK (partner_share >= 0 AND partner_share <= amount),
    created_at     TEXT NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%SZ', 'now')),
    CHECK (partner_id IS NOT NULL OR partner_share = 0),
    UNIQUE (service_id, effective_from)
) STRICT;

CREATE TABLE charges (
    id            TEXT PRIMARY KEY,
    client_id     TEXT NOT NULL REFERENCES clients(id),
    service_id    TEXT REFERENCES services(id),
    period        TEXT,
    description   TEXT NOT NULL,
    due_date      TEXT NOT NULL,
    amount        INTEGER NOT NULL CHECK (amount > 0),
    currency      TEXT NOT NULL REFERENCES currencies(code),
    partner_id    TEXT REFERENCES users(id),
    partner_share INTEGER NOT NULL DEFAULT 0 CHECK (partner_share >= 0 AND partner_share <= amount),
    cancelled_at  TEXT,
    created_at    TEXT NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%SZ', 'now')),
    CHECK (partner_id IS NOT NULL OR partner_share = 0)
) STRICT;
CREATE UNIQUE INDEX charges_service_period ON charges(service_id, period) WHERE service_id IS NOT NULL;
CREATE INDEX charges_client ON charges(client_id);
CREATE INDEX charges_partner ON charges(partner_id);

CREATE TABLE payments (
    id         TEXT PRIMARY KEY,
    charge_id  TEXT NOT NULL REFERENCES charges(id),
    paid_on    TEXT NOT NULL,
    amount     INTEGER NOT NULL CHECK (amount > 0),
    created_by TEXT REFERENCES users(id),
    created_at TEXT NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%SZ', 'now'))
) STRICT;
CREATE INDEX payments_charge ON payments(charge_id);

CREATE TABLE refunds (
    id          TEXT PRIMARY KEY,
    payment_id  TEXT NOT NULL REFERENCES payments(id),
    refunded_on TEXT NOT NULL,
    amount      INTEGER NOT NULL CHECK (amount > 0),
    reason      TEXT NOT NULL CHECK (length(trim(reason)) > 0),
    created_by  TEXT REFERENCES users(id),
    created_at  TEXT NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%SZ', 'now'))
) STRICT;
CREATE INDEX refunds_payment ON refunds(payment_id);

CREATE TABLE partner_moves (
    id         TEXT PRIMARY KEY,
    partner_id TEXT NOT NULL REFERENCES users(id),
    direction  TEXT NOT NULL CHECK (direction IN ('roisey_to_partner', 'partner_to_roisey')),
    moved_on   TEXT NOT NULL,
    amount     INTEGER NOT NULL CHECK (amount > 0),
    currency   TEXT NOT NULL REFERENCES currencies(code),
    note       TEXT,
    created_by TEXT REFERENCES users(id),
    created_at TEXT NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%SZ', 'now'))
) STRICT;
CREATE INDEX partner_moves_partner ON partner_moves(partner_id);

CREATE TABLE expenses (
    id           TEXT PRIMARY KEY,
    title        TEXT NOT NULL,
    category     TEXT NOT NULL,
    client_id    TEXT REFERENCES clients(id),
    amount       INTEGER NOT NULL CHECK (amount > 0),
    currency     TEXT NOT NULL REFERENCES currencies(code),
    expense_date TEXT NOT NULL,
    paid         INTEGER NOT NULL DEFAULT 0 CHECK (paid IN (0, 1)),
    created_at   TEXT NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%SZ', 'now'))
) STRICT;

CREATE TABLE requests (
    id          TEXT PRIMARY KEY,
    number      INTEGER NOT NULL CHECK (number >= 1000),
    client_id   TEXT NOT NULL REFERENCES clients(id),
    opened_by   TEXT REFERENCES users(id),
    target      TEXT NOT NULL CHECK (target IN ('dev', 'partner')),
    partner_id  TEXT REFERENCES users(id),
    assignee_id TEXT REFERENCES users(id),
    title       TEXT NOT NULL,
    type        TEXT NOT NULL CHECK (type IN ('bug', 'change', 'new', 'ads', 'question')),
    priority    TEXT NOT NULL DEFAULT 'normal' CHECK (priority IN ('normal', 'urgent')),
    status      TEXT NOT NULL DEFAULT 'new'
                CHECK (status IN ('new', 'review', 'working', 'info', 'approval', 'done', 'cancelled')),
    created_at  TEXT NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%SZ', 'now')),
    updated_at  TEXT NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%SZ', 'now')),
    CHECK ((target = 'partner') = (partner_id IS NOT NULL))
) STRICT;
CREATE UNIQUE INDEX requests_number ON requests(number);
CREATE INDEX requests_client ON requests(client_id);

CREATE TABLE request_items (
    id              TEXT PRIMARY KEY,
    request_id      TEXT NOT NULL REFERENCES requests(id),
    kind            TEXT NOT NULL CHECK (kind IN ('message', 'system', 'delivery')),
    author_id       TEXT REFERENCES users(id),
    body            TEXT NOT NULL,
    delivery_result TEXT CHECK (delivery_result IS NULL OR delivery_result IN ('approved', 'revision')),
    created_at      TEXT NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%SZ', 'now'))
) STRICT;
CREATE INDEX request_items_request ON request_items(request_id, created_at);

CREATE TABLE files (
    id              TEXT PRIMARY KEY,
    sha256          TEXT NOT NULL,
    name            TEXT NOT NULL,
    mime            TEXT NOT NULL,
    size            INTEGER NOT NULL CHECK (size >= 0),
    client_id       TEXT NOT NULL REFERENCES clients(id),
    request_item_id TEXT REFERENCES request_items(id),
    uploaded_by     TEXT REFERENCES users(id),
    created_at      TEXT NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%SZ', 'now'))
) STRICT;
CREATE INDEX files_client ON files(client_id);

CREATE TABLE tasks (
    id          TEXT PRIMARY KEY,
    title       TEXT NOT NULL,
    client_id   TEXT REFERENCES clients(id),
    assignee_id TEXT NOT NULL REFERENCES users(id),
    due_date    TEXT,
    group_name  TEXT NOT NULL DEFAULT '',
    done_at     TEXT,
    request_id  TEXT REFERENCES requests(id),
    recurring_id TEXT,
    created_at  TEXT NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%SZ', 'now'))
) STRICT;
CREATE INDEX tasks_assignee ON tasks(assignee_id, done_at);

CREATE TABLE reminders (
    id        TEXT PRIMARY KEY,
    text      TEXT NOT NULL,
    at        TEXT NOT NULL,
    owner_id  TEXT NOT NULL REFERENCES users(id),
    client_id TEXT REFERENCES clients(id),
    done_at   TEXT
) STRICT;

CREATE TABLE recurring_tasks (
    id          TEXT PRIMARY KEY,
    title       TEXT NOT NULL,
    assignee_id TEXT NOT NULL REFERENCES users(id),
    client_id   TEXT REFERENCES clients(id),
    freq        TEXT NOT NULL CHECK (freq IN ('daily', 'weekly', 'monthly')),
    interval    INTEGER NOT NULL DEFAULT 1 CHECK (interval BETWEEN 1 AND 365),
    weekday     INTEGER CHECK (weekday BETWEEN 1 AND 7),
    monthday    INTEGER CHECK (monthday BETWEEN 1 AND 31),
    next_date   TEXT NOT NULL,
    active      INTEGER NOT NULL DEFAULT 1 CHECK (active IN (0, 1))
) STRICT;
CREATE UNIQUE INDEX tasks_recurring_due ON tasks(recurring_id, due_date) WHERE recurring_id IS NOT NULL;

CREATE TABLE notifications (
    id         TEXT PRIMARY KEY,
    user_id    TEXT NOT NULL REFERENCES users(id) ON DELETE CASCADE,
    kind       TEXT NOT NULL,
    ref        TEXT NOT NULL,
    read_at    TEXT,
    created_at TEXT NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%SZ', 'now'))
) STRICT;
CREATE INDEX notifications_user ON notifications(user_id, read_at);

CREATE TABLE push_subscriptions (
    id         TEXT PRIMARY KEY,
    user_id    TEXT NOT NULL REFERENCES users(id) ON DELETE CASCADE,
    endpoint   TEXT NOT NULL UNIQUE,
    keys       TEXT NOT NULL,
    created_at TEXT NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%SZ', 'now'))
) STRICT;

CREATE TABLE audit (
    id        INTEGER PRIMARY KEY,
    actor_id  TEXT,
    view_as   TEXT,
    action    TEXT NOT NULL,
    entity    TEXT NOT NULL,
    entity_id TEXT,
    at        TEXT NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%SZ', 'now'))
) STRICT;
CREATE INDEX audit_at ON audit(at);

CREATE TABLE idempotency (
    request_id TEXT PRIMARY KEY,
    user_id    TEXT NOT NULL,
    response   TEXT NOT NULL,
    created_at TEXT NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%SZ', 'now'))
) STRICT;

CREATE TABLE import_log (
    id         INTEGER PRIMARY KEY,
    section    TEXT NOT NULL,
    item       TEXT NOT NULL,
    legacy     TEXT,
    imported   TEXT,
    ok         INTEGER NOT NULL CHECK (ok IN (0, 1)),
    created_at TEXT NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%SZ', 'now'))
) STRICT;

-- Append-only money history.
CREATE TRIGGER payments_no_update BEFORE UPDATE ON payments BEGIN SELECT RAISE(ABORT, 'append_only'); END;
CREATE TRIGGER payments_no_delete BEFORE DELETE ON payments BEGIN SELECT RAISE(ABORT, 'append_only'); END;
CREATE TRIGGER refunds_no_update BEFORE UPDATE ON refunds BEGIN SELECT RAISE(ABORT, 'append_only'); END;
CREATE TRIGGER refunds_no_delete BEFORE DELETE ON refunds BEGIN SELECT RAISE(ABORT, 'append_only'); END;
CREATE TRIGGER partner_moves_no_update BEFORE UPDATE ON partner_moves BEGIN SELECT RAISE(ABORT, 'append_only'); END;
CREATE TRIGGER partner_moves_no_delete BEFORE DELETE ON partner_moves BEGIN SELECT RAISE(ABORT, 'append_only'); END;
CREATE TRIGGER service_terms_no_update BEFORE UPDATE ON service_terms BEGIN SELECT RAISE(ABORT, 'append_only'); END;
CREATE TRIGGER service_terms_no_delete BEFORE DELETE ON service_terms BEGIN SELECT RAISE(ABORT, 'append_only'); END;

-- Net paid of a charge = payments − refunds of those payments.
CREATE TRIGGER payments_guard BEFORE INSERT ON payments BEGIN
    SELECT RAISE(ABORT, 'charge_cancelled')
    WHERE (SELECT cancelled_at FROM charges WHERE id = NEW.charge_id) IS NOT NULL;
    SELECT RAISE(ABORT, 'exceeds_remaining')
    WHERE NEW.amount > (SELECT amount FROM charges WHERE id = NEW.charge_id)
        - (SELECT COALESCE(SUM(amount), 0) FROM payments WHERE charge_id = NEW.charge_id)
        + (SELECT COALESCE(SUM(r.amount), 0) FROM refunds r
           JOIN payments p ON p.id = r.payment_id WHERE p.charge_id = NEW.charge_id);
END;

CREATE TRIGGER refunds_guard BEFORE INSERT ON refunds BEGIN
    SELECT RAISE(ABORT, 'exceeds_payment')
    WHERE NEW.amount > (SELECT amount FROM payments WHERE id = NEW.payment_id)
        - (SELECT COALESCE(SUM(amount), 0) FROM refunds WHERE payment_id = NEW.payment_id);
END;

-- Money terms of a charge are frozen; only cancellation may change, and only with zero net paid.
CREATE TRIGGER charges_terms_frozen BEFORE UPDATE OF amount, currency, partner_id, partner_share, client_id ON charges
WHEN NEW.amount IS NOT OLD.amount OR NEW.currency IS NOT OLD.currency
  OR NEW.partner_id IS NOT OLD.partner_id OR NEW.partner_share IS NOT OLD.partner_share
  OR NEW.client_id IS NOT OLD.client_id
BEGIN
    SELECT RAISE(ABORT, 'charge_terms_frozen')
    WHERE EXISTS (SELECT 1 FROM payments WHERE charge_id = OLD.id);
END;

CREATE TRIGGER charges_cancel_guard BEFORE UPDATE OF cancelled_at ON charges
WHEN NEW.cancelled_at IS NOT NULL AND OLD.cancelled_at IS NULL
BEGIN
    SELECT RAISE(ABORT, 'charge_has_payments')
    WHERE (SELECT COALESCE(SUM(amount), 0) FROM payments WHERE charge_id = OLD.id)
        - (SELECT COALESCE(SUM(r.amount), 0) FROM refunds r
           JOIN payments p ON p.id = r.payment_id WHERE p.charge_id = OLD.id) > 0;
END;

CREATE TRIGGER charges_no_delete BEFORE DELETE ON charges
BEGIN
    SELECT RAISE(ABORT, 'append_only')
    WHERE EXISTS (SELECT 1 FROM payments WHERE charge_id = OLD.id);
END;
