-- Co-author: OpenAI Codex. Never discard reviewed test batches on rollback.
DO $$ BEGIN
 IF EXISTS(SELECT FROM katalog.lab_customer_batch) THEN RAISE EXCEPTION 'Customer batches exist'; END IF;
END $$;
DROP TABLE katalog.lab_customer,katalog.lab_customer_batch;
