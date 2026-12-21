-- Co-author: OpenAI Codex
DO $$ BEGIN
 IF EXISTS(SELECT FROM portal.contact) THEN RAISE EXCEPTION 'Portal accounts exist'; END IF;
END $$;
DROP TABLE portal.contact;
DROP SCHEMA portal;
