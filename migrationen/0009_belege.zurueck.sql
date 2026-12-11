-- Rückwärtsskript zu 0009: nur zulässig, solange kein Beleg abgelegt ist
-- (Belege sind Aufzeichnungen mit Aufbewahrungspflicht, Kap. 39).
DO $$
BEGIN
  IF EXISTS (SELECT 1 FROM beleg.beleg) THEN
    RAISE EXCEPTION 'Belege vorhanden: Rückbau von 0009 verweigert';
  END IF;
  IF EXISTS (SELECT 1 FROM journal.ereignis
              WHERE event_type IN ('LIEFERSCHEIN_ERSTELLT', 'AUFTRAGSBESTAETIGUNG_ERSTELLT')) THEN
    RAISE EXCEPTION 'Ereignisse der neuen Typen vorhanden: Rückbau von 0009 verweigert';
  END IF;
END $$;
DROP TABLE beleg.archiv;
DROP TABLE beleg.datei;
DROP TABLE beleg.beleg;
DROP FUNCTION beleg.pdf_pruefen();
DROP FUNCTION beleg.referenz_pruefen();
ALTER TABLE journal.typ DISABLE TRIGGER kein_update;
DELETE FROM journal.typ WHERE name IN ('LIEFERSCHEIN_ERSTELLT', 'AUFTRAGSBESTAETIGUNG_ERSTELLT');
ALTER TABLE journal.typ ENABLE TRIGGER kein_update;
