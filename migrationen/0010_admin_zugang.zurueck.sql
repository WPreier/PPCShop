-- Rückwärtsskript zu 0010. Nur zulässig, solange kein Admin-Konto existiert
-- und keine Admin-Aktion mit Bestätigung server_konsole gebucht ist.
DO $$
BEGIN
  IF EXISTS (SELECT 1 FROM admin.konto)
     OR EXISTS (SELECT 1 FROM journal.admin_aktion WHERE bestaetigung = 'server_konsole')
     OR EXISTS (SELECT 1 FROM journal.ereignis WHERE event_type = 'ADMIN_PASSKEY_REGISTRIERT') THEN
    RAISE EXCEPTION 'Admin-Konten vorhanden: Rückbau von 0010 verweigert';
  END IF;
END $$;
DROP SCHEMA admin CASCADE;
ALTER TABLE journal.admin_aktion
    DROP CONSTRAINT admin_aktion_konsole_check,
    DROP CONSTRAINT admin_aktion_stufe4_check,
    DROP CONSTRAINT admin_aktion_bestaetigung_check;
ALTER TABLE journal.admin_aktion
    ADD CONSTRAINT admin_aktion_bestaetigung_check CHECK (bestaetigung IN
        ('keine', 'passkey', 'freigabesitzung', 'transaktionsbestaetigung')),
    ADD CONSTRAINT admin_aktion_check1 CHECK (stufe <> 4 OR bestaetigung = 'transaktionsbestaetigung');
ALTER TABLE journal.typ DISABLE TRIGGER kein_update;
DELETE FROM journal.typ WHERE name = 'ADMIN_PASSKEY_REGISTRIERT';
ALTER TABLE journal.typ ENABLE TRIGGER kein_update;
