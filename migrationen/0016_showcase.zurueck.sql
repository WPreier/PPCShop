-- Co-author: OpenAI Codex
DO $$ BEGIN
 IF EXISTS(SELECT FROM katalog.lab_revision) THEN RAISE EXCEPTION 'Catalog revisions exist'; END IF;
END $$;
DROP TABLE katalog.lab_revision;
