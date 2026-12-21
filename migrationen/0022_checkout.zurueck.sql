-- Co-author: OpenAI Codex
DO $$ BEGIN
 IF EXISTS(SELECT FROM portal.test_order) THEN RAISE EXCEPTION 'Test orders exist'; END IF;
END $$;
DROP FUNCTION portal.checkout(bytea,text,text,jsonb);
DROP TABLE portal.test_order;
