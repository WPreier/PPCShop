-- Co-author: OpenAI Codex. Never discard security history or active accounts.
DO $$ BEGIN IF EXISTS(SELECT FROM admin.konto) OR EXISTS(SELECT FROM admin.alert) OR EXISTS(SELECT FROM admin.console_event) THEN RAISE EXCEPTION 'Admin data exists'; END IF; END $$;
DROP TRIGGER login_result ON admin.anmeldung;
DROP FUNCTION admin.login_result();
DROP TABLE admin.console_event,admin.alert;
ALTER TABLE admin.konto DROP COLUMN failed,DROP COLUMN unlocks,DROP COLUMN locked_until,DROP COLUMN retired_at;
