-- Rückwärtsskript zu 0006. Nur zulässig, solange kein Ereignis dieser Typen gebucht ist.
DO $$
BEGIN
  IF EXISTS (SELECT 1 FROM journal.ereignis WHERE event_type IN (
      'COMPLIANCE_GEPRUEFT', 'VERPACKUNG_BEWERTET', 'EPR_GEBUCHT', 'EPR_MONATSBELEG',
      'MELDUNG_ENTWURF', 'MELDUNG_ABGESCHICKT', 'NACHWEIS_ERFASST')) THEN
    RAISE EXCEPTION 'Compliance-Ereignisse vorhanden: Rückbau von 0006 verweigert';
  END IF;
END $$;
ALTER TABLE journal.typ DISABLE TRIGGER kein_update;
DELETE FROM journal.typ WHERE name IN (
    'COMPLIANCE_GEPRUEFT', 'VERPACKUNG_BEWERTET', 'EPR_GEBUCHT', 'EPR_MONATSBELEG',
    'MELDUNG_ENTWURF', 'MELDUNG_ABGESCHICKT', 'NACHWEIS_ERFASST');
ALTER TABLE journal.typ ENABLE TRIGGER kein_update;
