-- Co-author: OpenAI Codex. Stop before losing any customer records.
DO $$ BEGIN
 IF EXISTS(SELECT FROM katalog.lab_direct) OR EXISTS(SELECT FROM katalog.customer_ref WHERE external_ref IS NULL)
 THEN RAISE EXCEPTION 'Direct customers exist'; END IF;
END $$;
DROP TABLE katalog.lab_direct;
ALTER TABLE katalog.customer_ref ALTER COLUMN external_ref SET NOT NULL;
