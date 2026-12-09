-- Plan 3 (requests). A file with `staged_by` set and no `request_item_id` is an upload
-- that has not been attached yet. `pushed_at` marks notifications the push worker handled.
ALTER TABLE notifications ADD COLUMN pushed_at TEXT;
ALTER TABLE files ADD COLUMN staged_by TEXT REFERENCES users(id);

CREATE INDEX files_item ON files(request_item_id);
CREATE INDEX files_sha ON files(sha256);
CREATE INDEX requests_status ON requests(status);
CREATE INDEX push_subscriptions_user ON push_subscriptions(user_id);

INSERT OR IGNORE INTO settings(key, value) VALUES ('auto_approve_days', '7');
