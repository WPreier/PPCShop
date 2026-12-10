-- Rückwärtsskript zu 0007. Nur zulässig, solange kein Ereignis der neuen Typen
-- gebucht und kein Preis veröffentlicht ist. Die Rolle ppc_feed bleibt bestehen
-- (Rollen gelten für den ganzen Cluster).
DO $$
BEGIN
  IF EXISTS (SELECT 1 FROM journal.ereignis WHERE event_type IN (
      'ARTIKEL_ANGELEGT', 'ARTIKEL_GEAENDERT', 'PREISLISTE_EINGELESEN', 'PREISLISTE_VERWORFEN',
      'ZUORDNUNG_BESTAETIGT', 'PREIS_VORGESCHLAGEN', 'PREIS_VERWORFEN', 'BESTELLBARKEIT_GEAENDERT'))
     OR EXISTS (SELECT 1 FROM preis.aktuell) THEN
    RAISE EXCEPTION 'Katalog- oder Preisereignisse vorhanden: Rückbau von 0007 verweigert';
  END IF;
END $$;
REVOKE EXECUTE ON FUNCTION journal.buchen(uuid, text, smallint, date, text, bytea, text, uuid, text, timestamptz, text, text, uuid, bytea[])
  FROM ppc_feed;
REVOKE ALL ON journal.typ FROM ppc_feed;
REVOKE USAGE ON SCHEMA journal FROM ppc_feed;
DROP SCHEMA preis CASCADE;
DROP SCHEMA einkauf CASCADE;
DROP SCHEMA katalog CASCADE;
ALTER TABLE journal.typ DISABLE TRIGGER kein_update;
DELETE FROM journal.typ WHERE name IN (
    'ARTIKEL_ANGELEGT', 'ARTIKEL_GEAENDERT', 'PREISLISTE_EINGELESEN', 'PREISLISTE_VERWORFEN',
    'ZUORDNUNG_BESTAETIGT', 'PREIS_VORGESCHLAGEN', 'PREIS_VERWORFEN', 'BESTELLBARKEIT_GEAENDERT');
ALTER TABLE journal.typ ENABLE TRIGGER kein_update;
