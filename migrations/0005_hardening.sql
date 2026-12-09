-- Plan 3 follow-up (#16).
-- A request_id answers only for the write it was first used on (method and path).
-- Rows from before this migration have an empty scope and match any write.
ALTER TABLE idempotency ADD COLUMN scope TEXT NOT NULL DEFAULT '';
-- The push worker reads unpushed notifications in creation order.
CREATE INDEX notifications_unpushed ON notifications(created_at) WHERE pushed_at IS NULL;
