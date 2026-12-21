-- Co-author: OpenAI Codex
DO $$ BEGIN
 IF EXISTS(SELECT FROM outbox.edition) OR EXISTS(SELECT FROM outbox.paper_sample) THEN
  RAISE EXCEPTION 'Template or paper history exists';
 END IF;
END $$;
DROP TABLE outbox.paper_sample,outbox.edition;
