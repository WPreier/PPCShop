-- Co-author: OpenAI Codex. Login state is serialized per account.
ALTER TABLE admin.konto ADD COLUMN failed smallint NOT NULL DEFAULT 0 CHECK(failed BETWEEN 0 AND 2),
 ADD COLUMN unlocks smallint NOT NULL DEFAULT 0 CHECK(unlocks BETWEEN 0 AND 10),
 ADD COLUMN locked_until timestamptz, ADD COLUMN retired_at timestamptz;
CREATE TABLE admin.alert (
 id bigint GENERATED ALWAYS AS IDENTITY PRIMARY KEY,
 account text NOT NULL REFERENCES admin.konto(id), created_at timestamptz NOT NULL,
 mail_sent timestamptz, ticket_sent timestamptz
);
CREATE TABLE admin.console_event (
 id bigint GENERATED ALWAYS AS IDENTITY PRIMARY KEY, created_at timestamptz NOT NULL DEFAULT now(),
 account text NOT NULL REFERENCES admin.konto(id), action text NOT NULL, reason text NOT NULL CHECK(length(trim(reason)) BETWEEN 1 AND 500)
);
ALTER TABLE admin.console_event OWNER TO ppc_migrate;
ALTER TABLE admin.alert OWNER TO ppc_migrate;
GRANT SELECT ON admin.alert,admin.console_event TO ppc_verify;
CREATE TRIGGER immutable BEFORE UPDATE OR DELETE ON admin.console_event FOR EACH ROW EXECUTE FUNCTION schutz.unveraenderlich();
CREATE TRIGGER no_truncate BEFORE TRUNCATE ON admin.console_event FOR EACH STATEMENT EXECUTE FUNCTION schutz.unveraenderlich();
-- Preserve existing codes until expiry. The HTTP allowlist blocks legacy approvals.
CREATE FUNCTION admin.login_result() RETURNS trigger LANGUAGE plpgsql SECURITY DEFINER SET search_path=pg_catalog AS $$
DECLARE k admin.konto%ROWTYPE;
BEGIN
 SELECT * INTO k FROM admin.konto WHERE id=NEW.konto_id FOR UPDATE;
 IF NOT FOUND OR k.gesperrt OR k.locked_until>NEW.zeit THEN RETURN NEW; END IF;
 IF NEW.ergebnis='erfolg' THEN
  UPDATE admin.konto SET failed=0,locked_until=NULL WHERE id=k.id;
 ELSIF k.failed<2 THEN
  UPDATE admin.konto SET failed=failed+1,locked_until=NULL WHERE id=k.id;
 ELSE
  UPDATE admin.konto SET failed=0,unlocks=unlocks+1,
   locked_until=NEW.zeit+interval '10 minutes',gesperrt=(k.unlocks>=9) WHERE id=k.id;
  UPDATE admin.sitzung SET beendet_am=NEW.zeit,beendet_grund='sperre' WHERE konto_id=k.id AND beendet_am IS NULL;
  UPDATE admin.challenge SET verbraucht_am=NEW.zeit WHERE konto_id=k.id AND verbraucht_am IS NULL;
  IF k.unlocks>=9 THEN
   INSERT INTO admin.alert(account,created_at) VALUES(k.id,NEW.zeit);
   UPDATE admin.einrichtung SET verbraucht_am=NEW.zeit WHERE konto_id=k.id AND verbraucht_am IS NULL;
  END IF;
 END IF;
 RETURN NEW;
END $$;
ALTER FUNCTION admin.login_result() OWNER TO ppc_migrate;
REVOKE ALL ON FUNCTION admin.login_result() FROM PUBLIC;
CREATE TRIGGER login_result AFTER INSERT ON admin.anmeldung FOR EACH ROW EXECUTE FUNCTION admin.login_result();
