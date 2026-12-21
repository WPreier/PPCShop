-- Co-author: OpenAI Codex. Source-specific SKU, separate from the product barcode.
ALTER TABLE admin.sitzung ADD COLUMN remembered boolean NOT NULL DEFAULT false;
ALTER TABLE katalog.artikel ADD COLUMN source_id text REFERENCES einkauf.lieferant(id),
 ADD COLUMN batch text CHECK (batch=btrim(batch) AND length(batch) BETWEEN 1 AND 80);
UPDATE katalog.artikel a SET source_id=r.data->>'supplier'
FROM (SELECT DISTINCT ON(number) number,data FROM katalog.lab_revision ORDER BY number,revision DESC) r
WHERE a.artikelnummer=r.number;
ALTER TABLE katalog.artikel DROP CONSTRAINT artikel_hersteller_id_mpn_key, DROP CONSTRAINT artikel_gtin_key;
CREATE UNIQUE INDEX article_source_unique ON katalog.artikel
 (hersteller_id,source_id,btrim(mpn),batch) NULLS NOT DISTINCT WHERE mpn IS NOT NULL;
CREATE UNIQUE INDEX legacy_gtin_unique ON katalog.artikel(gtin) WHERE mpn IS NULL OR source_id IS NULL;
CREATE INDEX article_gtin_lookup ON katalog.artikel(gtin);
CREATE FUNCTION katalog.check_barcode() RETURNS trigger LANGUAGE plpgsql AS $$
BEGIN
 IF NEW.gtin IS NOT NULL THEN
  PERFORM pg_advisory_xact_lock(701928,hashtext(NEW.gtin));
  IF EXISTS(SELECT FROM katalog.artikel a WHERE a.gtin=NEW.gtin AND a.artikelnummer<>NEW.artikelnummer
     AND (a.hersteller_id<>NEW.hersteller_id OR btrim(a.mpn) IS DISTINCT FROM btrim(NEW.mpn)
     OR a.source_id IS NULL OR NEW.source_id IS NULL OR NEW.mpn IS NULL))
  THEN RAISE EXCEPTION 'Barcode already identifies a different product'; END IF;
 END IF;
 RETURN NEW;
END $$;
CREATE TRIGGER check_barcode BEFORE INSERT OR UPDATE OF gtin,mpn,hersteller_id,source_id ON katalog.artikel
 FOR EACH ROW EXECUTE FUNCTION katalog.check_barcode();
-- Store public attributes separately from internal compatibility and purchasing data.
ALTER TABLE katalog.artikelgruppe ADD COLUMN lab_defaults jsonb NOT NULL DEFAULT '{}'::jsonb,
 ADD COLUMN lab_rule jsonb;
