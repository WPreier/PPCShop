-- Co-author: OpenAI Codex
DO $$ BEGIN
 IF EXISTS(SELECT FROM outbox.preview WHERE expires_at > clock_timestamp()) THEN
  RAISE EXCEPTION 'Active sample previews exist';
 END IF;
END $$;
DROP TABLE outbox.preview;
