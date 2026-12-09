-- Rückwärtsskript zu 0003. Nur zulässig, solange keine Exporte und Admin-Aktionen abgelegt sind.
DO $$
BEGIN
  IF EXISTS (SELECT 1 FROM journal.export) OR EXISTS (SELECT 1 FROM journal.admin_aktion) THEN
    RAISE EXCEPTION 'Exporte oder Admin-Aktionen vorhanden: Rückbau von 0003 verweigert';
  END IF;
END $$;
DROP FUNCTION journal.admin_aktion_ablegen(uuid, text, smallint, text, text, text, text);
DROP TABLE journal.admin_aktion;
DROP FUNCTION journal.export_ablegen(uuid, text, bigint, bigint, bigint, bytea, text);
DROP TABLE journal.export;
