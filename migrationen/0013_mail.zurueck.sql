-- Co-author: OpenAI Codex
DO $$ BEGIN
 IF EXISTS(SELECT FROM outbox.mail_probe) OR EXISTS(SELECT FROM outbox.job WHERE purpose LIKE 'lab.mail.%') THEN
  RAISE EXCEPTION 'Mail probes exist';
 END IF;
END $$;
DROP TABLE outbox.mail_probe;
