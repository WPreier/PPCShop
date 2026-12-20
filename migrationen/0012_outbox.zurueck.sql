-- Co-author: OpenAI Codex. Never discard delivery history.
DO $$ BEGIN
 IF EXISTS(SELECT FROM outbox.job) OR EXISTS(SELECT FROM outbox.probe_receipt) THEN
 RAISE EXCEPTION 'Outbox contains delivery history';
 END IF;
END $$;
DROP TABLE outbox.probe_receipt,outbox.job;
DROP SCHEMA outbox;
