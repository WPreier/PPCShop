-- Rückwärtsskript zu 0002. Nur zulässig, solange keine Siegel und keine Nummern vergeben sind.
DO $$
BEGIN
  IF EXISTS (SELECT 1 FROM journal.siegel) OR EXISTS (SELECT 1 FROM beleg.nummernkreis) THEN
    RAISE EXCEPTION 'Siegel oder Belegnummern vorhanden: Rückbau von 0002 verweigert';
  END IF;
END $$;
DROP SCHEMA beleg CASCADE;
DROP FUNCTION journal.siegel_ablegen(bigint, bigint, bigint, bytea, bytea, bytea, bytea, text, bytea);
DROP TABLE journal.siegel;
