-- Rückwärtsskript zu 0008. Nur zulässig, solange kein Ereignis der neuen
-- Typen gebucht ist, kein Bestand, kein offener Punkt und keine Lagerregel
-- existiert und kein Artikel Merkmale hat.
DO $$
BEGIN
  IF EXISTS (SELECT 1 FROM journal.ereignis WHERE event_type IN (
      'RESERVIERUNG_ANGELEGT', 'RESERVIERUNG_FEST', 'RESERVIERUNG_FREIGEGEBEN',
      'LIEFERANTENBESTELLUNG_ANGELEGT'))
     OR EXISTS (SELECT 1 FROM lager.bestand)
     OR EXISTS (SELECT 1 FROM lager.artikel_lagerregel)
     OR EXISTS (SELECT 1 FROM aufgabe.punkt)
     OR EXISTS (SELECT 1 FROM katalog.artikel WHERE merkmale <> '{}'::jsonb OR kategorie IS NOT NULL
                                                 OR art <> 'ware') THEN
    RAISE EXCEPTION 'Lager-, Merkmals- oder Aufgabendaten vorhanden: Rückbau von 0008 verweigert';
  END IF;
END $$;
DROP TABLE einkauf.bestellung;
DROP SCHEMA aufgabe CASCADE;
DROP SCHEMA lager CASCADE;
DROP INDEX katalog.artikel_merkmale;
DROP INDEX katalog.artikel_kategorie;
ALTER TABLE katalog.artikel DROP COLUMN merkmale, DROP COLUMN kategorie, DROP COLUMN art;
ALTER TABLE journal.typ DISABLE TRIGGER kein_update;
DELETE FROM journal.typ WHERE name IN (
    'RESERVIERUNG_ANGELEGT', 'RESERVIERUNG_FEST', 'RESERVIERUNG_FREIGEGEBEN',
    'LIEFERANTENBESTELLUNG_ANGELEGT');
ALTER TABLE journal.typ ENABLE TRIGGER kein_update;
