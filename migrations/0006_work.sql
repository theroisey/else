-- Plan 4: tasks, reminders and recurring tasks (spec §8).
-- A reminder fires once: fired_at is set when its notification is created.
ALTER TABLE reminders ADD COLUMN fired_at TEXT;
CREATE INDEX tasks_request ON tasks(request_id) WHERE request_id IS NOT NULL;
CREATE INDEX reminders_due ON reminders(at) WHERE fired_at IS NULL AND done_at IS NULL;
CREATE INDEX recurring_due ON recurring_tasks(next_date) WHERE active = 1;
