-- When the user first signed in. Re-enabling a disabled user restores 'invited'
-- when this is NULL, so an invite never becomes active without a login.
ALTER TABLE users ADD COLUMN activated_at TEXT;
-- Existing active or disabled users are treated as having signed in.
UPDATE users SET activated_at = created_at WHERE status IN ('active', 'disabled');
