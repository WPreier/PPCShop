-- 0025 Artikelrevision, CRADiPa-Nachweis je Artikel, Erreichbarkeit, Höchstgrenzen
-- (ShopPlan Kap. 44 §1, 50 SD-04, 51 „Ein Geschäftsfall über alle Systeme“;
-- Vorgaben von Wolfgang Preier vom 23.12.2026 zu A-AUF-04, -06, -07).

-- ------------------------------------------------------------- Gewicht und Maße
-- Mit Verpackung, wie versendet. NULL = noch nicht gepflegt.
ALTER TABLE katalog.artikel
    ADD COLUMN gewicht_g integer CHECK (gewicht_g BETWEEN 1 AND 10000000),
    ADD COLUMN laenge_mm integer CHECK (laenge_mm BETWEEN 1 AND 10000),
    ADD COLUMN breite_mm integer CHECK (breite_mm BETWEEN 1 AND 10000),
    ADD COLUMN hoehe_mm  integer CHECK (hoehe_mm BETWEEN 1 AND 10000),
    ADD CONSTRAINT artikel_masse_vollstaendig
        CHECK (num_nulls(gewicht_g, laenge_mm, breite_mm, hoehe_mm) IN (0, 4));

-- ------------------------------------------------------------- Revision
-- Unveränderlicher Stand der Artikelangaben. Der Trigger schreibt sie bei jeder
-- Änderung, egal welches Programm den Artikel ändert. Preis, Bestand und Status
-- gehören nicht dazu, sie haben eigene Verläufe.
CREATE TABLE katalog.artikel_revision (
    artikelnummer text NOT NULL REFERENCES katalog.artikel (artikelnummer),
    revision      integer NOT NULL CHECK (revision >= 1),
    sha256        bytea NOT NULL CHECK (length(sha256) = 32),
    daten         jsonb NOT NULL CHECK (jsonb_typeof(daten) = 'object'),
    angelegt      timestamptz NOT NULL,
    PRIMARY KEY (artikelnummer, revision)
);
COMMENT ON TABLE katalog.artikel_revision IS 'Datenklasse A; Frist: solange eine Bestellung darauf verweist, mindestens 10 Jahre';

CREATE FUNCTION katalog.revision_daten(a katalog.artikel) RETURNS jsonb
LANGUAGE sql STABLE SET search_path = pg_catalog, pg_temp AS $$
  SELECT jsonb_build_object(
    'gtin', a.gtin, 'hersteller', a.hersteller_id, 'mpn', a.mpn, 'name', a.name,
    'beschreibung', a.beschreibung, 'gruppe', a.gruppe_id, 'art', a.art,
    'kategorie', a.kategorie, 'merkmale', a.merkmale, 'lieferant', a.source_id, 'charge', a.batch,
    'gewicht_g', a.gewicht_g, 'laenge_mm', a.laenge_mm, 'breite_mm', a.breite_mm,
    'hoehe_mm', a.hoehe_mm)
$$;

CREATE FUNCTION katalog.revision_schreiben() RETURNS trigger
LANGUAGE plpgsql SECURITY DEFINER SET search_path = pg_catalog, pg_temp AS $$
DECLARE
  neu jsonb := katalog.revision_daten(NEW);
  letzte katalog.artikel_revision%ROWTYPE;
BEGIN
  SELECT * INTO letzte FROM katalog.artikel_revision
   WHERE artikelnummer = NEW.artikelnummer ORDER BY revision DESC LIMIT 1;
  IF letzte.daten IS DISTINCT FROM neu THEN
    INSERT INTO katalog.artikel_revision (artikelnummer, revision, sha256, daten, angelegt)
    VALUES (NEW.artikelnummer, coalesce(letzte.revision, 0) + 1,
            sha256(convert_to(neu::text, 'UTF8')), neu, NEW.geaendert);
  END IF;
  RETURN NULL;
END $$;

INSERT INTO katalog.artikel_revision (artikelnummer, revision, sha256, daten, angelegt)
SELECT a.artikelnummer, 1, sha256(convert_to(katalog.revision_daten(a)::text, 'UTF8')),
       katalog.revision_daten(a), a.geaendert
  FROM katalog.artikel a;

CREATE TRIGGER revision AFTER INSERT OR UPDATE ON katalog.artikel
    FOR EACH ROW EXECUTE FUNCTION katalog.revision_schreiben();

-- ------------------------------------------------------------- Nachweis
-- Prüfentscheidung aus CRADiPa je Artikel und Lieferland. Die Akte bleibt in
-- CRADiPa, hier stehen Verweis, Prüfzeit, Gültigkeit und Ampel. Es gilt immer
-- die jüngste Zeile.
CREATE TABLE katalog.nachweis (
    id            bigint GENERATED ALWAYS AS IDENTITY PRIMARY KEY,
    artikelnummer text NOT NULL,
    revision      integer NOT NULL,
    land          text NOT NULL CHECK (land ~ '^[A-Z]{2}$'),
    ampel         text NOT NULL CHECK (ampel IN ('gruen', 'gelb', 'rot')),
    cce_sha256    bytea NOT NULL CHECK (length(cce_sha256) = 32),
    regelstand    text NOT NULL CHECK (length(regelstand) BETWEEN 1 AND 100),
    regeln        text[] NOT NULL,
    geprueft      timestamptz NOT NULL,
    gueltig_bis   timestamptz NOT NULL,
    event_id      uuid NOT NULL UNIQUE,
    FOREIGN KEY (artikelnummer, revision) REFERENCES katalog.artikel_revision (artikelnummer, revision),
    CHECK (gueltig_bis > geprueft)
);
CREATE INDEX nachweis_artikel ON katalog.nachweis (artikelnummer, land, id DESC);
COMMENT ON TABLE katalog.nachweis IS 'Datenklasse A; Frist: 10 Jahre ab der letzten Lieferung (Kap. 44 §1)';

CREATE TRIGGER kein_update BEFORE UPDATE OR DELETE ON katalog.artikel_revision
    FOR EACH ROW EXECUTE FUNCTION schutz.unveraenderlich();
CREATE TRIGGER kein_update BEFORE UPDATE OR DELETE ON katalog.nachweis
    FOR EACH ROW EXECUTE FUNCTION schutz.unveraenderlich();
CREATE TRIGGER kein_truncate BEFORE TRUNCATE ON katalog.artikel_revision
    FOR EACH STATEMENT EXECUTE FUNCTION schutz.unveraenderlich();
CREATE TRIGGER kein_truncate BEFORE TRUNCATE ON katalog.nachweis
    FOR EACH STATEMENT EXECUTE FUNCTION schutz.unveraenderlich();

-- ------------------------------------------------------------- Auftragsposition
-- NULL nur bei Bestellungen von vor dieser Migration; nachweis auch bei
-- Dienstleistungen, lieferant auch bei Ware ganz aus eigenem Bestand.
ALTER TABLE auftrag.position
    ADD COLUMN artikel_revision integer,
    ADD COLUMN nachweis bigint REFERENCES katalog.nachweis (id),
    ADD COLUMN lieferant text REFERENCES einkauf.lieferant (id),
    ADD FOREIGN KEY (artikelnummer, artikel_revision)
        REFERENCES katalog.artikel_revision (artikelnummer, revision);

-- ------------------------------------------------------------- Vorgaben des Betriebs
-- Je eine Zeile, änderbar mit Admin-Stufe 3 (ADMIN_AKTION).
CREATE SCHEMA betrieb AUTHORIZATION ppc_migrate;

-- Wann PPC erreichbar ist: für Freigaben, Versand und neue Benutzer. Ortszeit Wien.
CREATE TABLE betrieb.erreichbarkeit (
    id        boolean PRIMARY KEY DEFAULT true CHECK (id),
    tage      smallint[] NOT NULL CHECK (cardinality(tage) >= 1 AND tage <@ ARRAY[1, 2, 3, 4, 5, 6, 7]::smallint[]),
    von       time NOT NULL,
    bis       time NOT NULL,
    -- Länder, deren bundesweite Feiertage frei sind
    feiertage text[] NOT NULL CHECK (feiertage <@ ARRAY['AT', 'DE', 'HU']),
    CHECK (von < bis)
);
COMMENT ON TABLE betrieb.erreichbarkeit IS 'Datenklasse C; Frist: Verlauf steht im Journal';
INSERT INTO betrieb.erreichbarkeit (tage, von, bis, feiertage)
VALUES ('{1,2,3,4}', '09:00', '17:00', '{AT,DE,HU}');

-- Höchstgrenzen je Bestellung, Beträge brutto. Darüber nur nach Vereinbarung.
CREATE TABLE betrieb.hoechstgrenze (
    id                 boolean PRIMARY KEY DEFAULT true CHECK (id),
    rechnung_cent      bigint NOT NULL CHECK (rechnung_cent > 0),
    -- Überweisung und alles über Stripe
    online_cent        bigint NOT NULL CHECK (online_cent > 0),
    -- Private mit Karte, Klarna oder PayPal (O-108)
    karte_privat_cent  bigint NOT NULL CHECK (karte_privat_cent > 0),
    volumen_cm3        bigint NOT NULL CHECK (volumen_cm3 BETWEEN 1 AND 1000000000),
    gewicht_g          bigint NOT NULL CHECK (gewicht_g > 0)
);
COMMENT ON TABLE betrieb.hoechstgrenze IS 'Datenklasse C; Frist: Verlauf steht im Journal';
INSERT INTO betrieb.hoechstgrenze (rechnung_cent, online_cent, karte_privat_cent, volumen_cm3, gewicht_g)
VALUES (200000, 500000, 100000, 500000, 250000);

-- Höhere Grenzen, die PPC mit einem Kunden vereinbart hat. NULL = allgemeine Grenze.
CREATE TABLE kunde.vereinbarung (
    kundennummer text PRIMARY KEY REFERENCES kunde.konto (kundennummer),
    betrag_cent  bigint CHECK (betrag_cent > 0),
    volumen_cm3  bigint CHECK (volumen_cm3 BETWEEN 1 AND 1000000000),
    gewicht_g    bigint CHECK (gewicht_g > 0),
    gueltig_bis  date NOT NULL,
    CHECK (num_nonnulls(betrag_cent, volumen_cm3, gewicht_g) >= 1)
);
COMMENT ON TABLE kunde.vereinbarung IS 'Datenklasse B; Frist: wie kunde.konto';

DO $$
DECLARE t text;
BEGIN
  FOREACH t IN ARRAY ARRAY['katalog.artikel_revision', 'katalog.nachweis', 'betrieb.erreichbarkeit',
      'betrieb.hoechstgrenze', 'kunde.vereinbarung'] LOOP
    EXECUTE format('ALTER TABLE %s OWNER TO ppc_migrate', t);
    EXECUTE format('REVOKE ALL ON %s FROM PUBLIC', t);
  END LOOP;
END $$;
ALTER FUNCTION katalog.revision_daten(katalog.artikel) OWNER TO ppc_migrate;
ALTER FUNCTION katalog.revision_schreiben() OWNER TO ppc_migrate;
REVOKE ALL ON FUNCTION katalog.revision_daten(katalog.artikel), katalog.revision_schreiben() FROM PUBLIC;

GRANT USAGE ON SCHEMA betrieb TO ppc_core, ppc_verify;
GRANT SELECT ON katalog.artikel_revision TO ppc_core, ppc_verify;
GRANT SELECT, INSERT ON katalog.nachweis TO ppc_core;
GRANT SELECT ON katalog.nachweis TO ppc_verify;
GRANT SELECT, UPDATE ON betrieb.erreichbarkeit, betrieb.hoechstgrenze TO ppc_core;
GRANT SELECT ON betrieb.erreichbarkeit, betrieb.hoechstgrenze TO ppc_verify;
GRANT SELECT, INSERT, UPDATE, DELETE ON kunde.vereinbarung TO ppc_core;
