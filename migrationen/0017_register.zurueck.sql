-- Co-author: OpenAI Codex
DO $$ BEGIN
 IF EXISTS(SELECT FROM katalog.group_parent) OR EXISTS(SELECT FROM katalog.extra_group) OR EXISTS(SELECT FROM katalog.customer_ref) THEN RAISE EXCEPTION 'Register in use'; END IF;
END $$;
DROP VIEW katalog.paths;
DROP TABLE katalog.group_parent,katalog.extra_group;
DROP FUNCTION katalog.avoid_cycle();
DROP TRIGGER track_number ON katalog.hersteller;
DROP TRIGGER track_number ON katalog.artikelgruppe;
DROP TRIGGER track_number ON einkauf.lieferant;
DROP TRIGGER track_number ON katalog.customer_ref;
DROP TRIGGER track_number ON katalog.artikel;
DROP FUNCTION katalog.track_number(),katalog.next_code(text);
DROP TABLE katalog.customer_ref,katalog.number_register;
DROP SEQUENCE katalog.master_seq,katalog.article_seq;
