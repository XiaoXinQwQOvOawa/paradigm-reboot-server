-- One-off migration: turn UID (username_code) into a global number assigned in
-- registration order, instead of a per-username suffix.
--
-- Back up the table first and stop the Node server while this runs:
--   mysqldump -h127.0.0.1 -u<user> -p paradigm users > users_backup.sql
--   mysql -h127.0.0.1 -u<user> -p paradigm < scripts/migrate_uid_registration_order.sql
--
-- Existing accounts are renumbered 1..N by created_at (oldest first). The
-- number is fixed for the account afterwards: renaming does not change it and
-- new registrations get the next AUTO_INCREMENT value.

CREATE TEMPORARY TABLE tmp_user_uid AS
SELECT id, ROW_NUMBER() OVER (ORDER BY created_at ASC, id ASC) AS new_code
FROM users;

ALTER TABLE users DROP INDEX uq_users_username_code;

UPDATE users u
JOIN tmp_user_uid t ON u.id = t.id
SET u.username_code = t.new_code,
    u.data = JSON_SET(u.data, '$.usernameCode', t.new_code);

ALTER TABLE users ADD UNIQUE KEY uq_users_username_code (username_code);
ALTER TABLE users MODIFY username_code INT NOT NULL AUTO_INCREMENT;

DROP TEMPORARY TABLE tmp_user_uid;

SELECT username_code, username, email, created_at FROM users ORDER BY username_code;
