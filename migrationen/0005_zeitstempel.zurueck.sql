-- Rückwärtsskript zu 0005. Nur zulässig, solange keine Zeitstempel abgelegt sind.
DO $$
BEGIN
  IF EXISTS (SELECT 1 FROM journal.zeitstempel) THEN
    RAISE EXCEPTION 'Zeitstempel vorhanden: Rückbau von 0005 verweigert';
  END IF;
END $$;
DROP FUNCTION journal.zeitstempel_ablegen(bigint, bytea, bytea, timestamptz, text, text, text);
DROP TABLE journal.zeitstempel;
