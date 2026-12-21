-- Co-author: OpenAI Codex. Refuse lossy rollback.
DO $$ BEGIN
 IF EXISTS(SELECT FROM katalog.artikel WHERE batch IS NOT NULL)
 OR EXISTS(SELECT FROM katalog.artikelgruppe WHERE lab_defaults<>'{}'::jsonb OR lab_rule IS NOT NULL)
 THEN RAISE EXCEPTION 'Source or group data in use'; END IF;
END $$;
ALTER TABLE katalog.artikelgruppe DROP COLUMN lab_defaults,DROP COLUMN lab_rule;
DROP TRIGGER check_barcode ON katalog.artikel;
DROP FUNCTION katalog.check_barcode();
DROP INDEX katalog.article_source_unique,katalog.legacy_gtin_unique,katalog.article_gtin_lookup;
ALTER TABLE katalog.artikel ADD UNIQUE(hersteller_id,mpn),ADD UNIQUE(gtin),DROP COLUMN source_id,DROP COLUMN batch;
ALTER TABLE admin.sitzung DROP COLUMN remembered;
