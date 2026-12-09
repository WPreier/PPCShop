-- Rückwärtsskript zu 0001 (Kap. 36: jede Migration hat ein geprüftes Rückwärtsskript).
-- Nur zulässig, solange das Journal leer ist. Ein Journal mit Ereignissen wird
-- nie zurückgebaut; ein Rückfall der Software lässt das Schema stehen.
DO $$
BEGIN
  IF EXISTS (SELECT 1 FROM journal.ereignis) THEN
    RAISE EXCEPTION 'Journal enthält Ereignisse: Rückbau von 0001 verweigert';
  END IF;
END $$;

DROP EVENT TRIGGER journal_drop;
DROP EVENT TRIGGER journal_ddl;
DROP SCHEMA journal CASCADE;
DROP SCHEMA schutz CASCADE;
-- Rollen bleiben bestehen (sie gelten für den ganzen Cluster).
