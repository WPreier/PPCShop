-- 0009 Belege (ppc-docgen, ShopPlan Kap. 12 und 40, Arbeitspaket AP-2).
--
-- Jeder Beleg (Rechnung, Gutschrift, Lieferschein, Auftragsbestätigung,
-- Mahnung, Angebot) wird mit seinem Rechnungsdatenmodell beleg/1, dem PDF/A-3b
-- und den eingebetteten E-Rechnungen abgelegt. Nichts wird geändert oder
-- gelöscht: UPDATE, DELETE und TRUNCATE lehnt die Datenbank ab (auch für den
-- Eigentümer, über schutz.unveraenderlich). Korrekturen sind neue Belege
-- (Gutschrift mit Bezug, Kap. 12). Der SHA-256 des PDFs steht hier, im
-- Ereignis RECHNUNG_ERSTELLT (bzw. Art) als Beleg-Hash und damit im
-- Merkle-Baum des Tagessiegels.

-- Neue Ereignistypen; RECHNUNG_ERSTELLT, GUTSCHRIFT_ERSTELLT, MAHNUNG_ERSTELLT
-- und ANGEBOT_ERSTELLT gibt es seit 0001.
INSERT INTO journal.typ (name, schema_version_max, nur_information) VALUES
    ('LIEFERSCHEIN_ERSTELLT', 1, true),
    ('AUFTRAGSBESTAETIGUNG_ERSTELLT', 1, true);

CREATE TABLE beleg.beleg (
    nummer           text    PRIMARY KEY CHECK (nummer ~ '^[A-Z]{2}-[0-9]{4}-[0-9]{6}$'),
    art              text    NOT NULL CHECK (art IN ('rechnung', 'gutschrift', 'lieferschein',
                                                     'auftragsbestaetigung', 'mahnung', 'angebot')),
    kreis            text    GENERATED ALWAYS AS (substr(nummer, 1, 2)) STORED
                             REFERENCES beleg.kreis (kreis),
    datum            date    NOT NULL,
    kunde            text    NOT NULL DEFAULT '' CHECK (length(kunde) <= 40),
    zahlungsreferenz text    NOT NULL CHECK (zahlungsreferenz ~ '^[0-9]{16}$'),
    netto_cent       bigint  NOT NULL,
    steuer_cent      bigint  NOT NULL,
    brutto_cent      bigint  NOT NULL CHECK (brutto_cent = netto_cent + steuer_cent),
    zahlbar_cent     bigint  NOT NULL,
    waehrung         text    NOT NULL CHECK (waehrung = 'EUR'),
    modell_fassung   text    NOT NULL CHECK (modell_fassung = 'beleg/1'),
    modell           jsonb   NOT NULL CHECK (modell ->> 'nummer' = nummer
                                             AND modell ->> 'modell' = modell_fassung),
    modell_sha256    bytea   NOT NULL CHECK (length(modell_sha256) = 32),
    vorlage          text    NOT NULL CHECK (vorlage ~ '^beleg-[0-9]+@[0-9a-f]{12}$'),
    pdf_sha256       bytea   NOT NULL UNIQUE CHECK (length(pdf_sha256) = 32),
    bezug            text[]  NOT NULL DEFAULT '{}',
    event_id         uuid    NOT NULL UNIQUE,
    erstellt         timestamptz NOT NULL,
    erstellt_von     text    NOT NULL CHECK (length(erstellt_von) BETWEEN 1 AND 120),
    -- Kreis passt zur Art, Jahr der Nummer = Jahr des Belegdatums.
    CHECK ((art, substr(nummer, 1, 2)) IN (('rechnung', 'RE'), ('gutschrift', 'GU'),
            ('lieferschein', 'LS'), ('auftragsbestaetigung', 'AU'), ('mahnung', 'MA'),
            ('angebot', 'AN'))),
    CHECK (substr(nummer, 4, 4)::integer = extract(year FROM datum)::integer),
    -- Gutschrift nur mit Bezug auf die Originalrechnung (Kap. 12).
    CHECK (art <> 'gutschrift' OR cardinality(bezug) >= 1)
);
ALTER TABLE beleg.beleg OWNER TO ppc_migrate;
CREATE INDEX beleg_kunde ON beleg.beleg (kunde, datum) WHERE kunde <> '';
CREATE INDEX beleg_datum ON beleg.beleg (datum);
CREATE INDEX beleg_bezug ON beleg.beleg USING gin (bezug);

-- Die Zahlungsreferenz muss zur Nummer passen (gleiche Rechnung wie ppc-beleg).
CREATE FUNCTION beleg.referenz_pruefen() RETURNS trigger
LANGUAGE plpgsql
SET search_path = pg_catalog, pg_temp
AS $$
BEGIN
  IF NEW.zahlungsreferenz IS DISTINCT FROM beleg.zahlungsreferenz(NEW.nummer) THEN
    RAISE EXCEPTION 'Zahlungsreferenz % passt nicht zu %', NEW.zahlungsreferenz, NEW.nummer
      USING ERRCODE = 'check_violation';
  END IF;
  RETURN NEW;
END $$;
ALTER FUNCTION beleg.referenz_pruefen() OWNER TO ppc_migrate;
CREATE TRIGGER referenz BEFORE INSERT ON beleg.beleg
  FOR EACH ROW EXECUTE FUNCTION beleg.referenz_pruefen();

-- Dateien je Beleg: das PDF und die eingebetteten E-Rechnungen. Der Hash wird
-- von der Datenbank selbst nachgerechnet.
CREATE TABLE beleg.datei (
    nummer      text    NOT NULL REFERENCES beleg.beleg (nummer),
    name        text    NOT NULL CHECK (name ~ '^[A-Za-z0-9][A-Za-z0-9._-]{0,79}$'),
    mime        text    NOT NULL CHECK (mime IN ('application/pdf', 'text/xml')),
    sha256      bytea   NOT NULL CHECK (sha256 = sha256(inhalt)),
    inhalt      bytea   NOT NULL CHECK (length(inhalt) BETWEEN 1 AND 20971520),
    eingebettet boolean NOT NULL,
    PRIMARY KEY (nummer, name)
);
ALTER TABLE beleg.datei OWNER TO ppc_migrate;

-- Das PDF eines Belegs hat den Hash aus beleg.beleg.
CREATE FUNCTION beleg.pdf_pruefen() RETURNS trigger
LANGUAGE plpgsql
SET search_path = pg_catalog, pg_temp
AS $$
BEGIN
  IF NEW.mime = 'application/pdf' AND NOT EXISTS (
       SELECT 1 FROM beleg.beleg b
        WHERE b.nummer = NEW.nummer AND NEW.name = b.nummer || '.pdf'
          AND b.pdf_sha256 = NEW.sha256) THEN
    RAISE EXCEPTION 'PDF % passt nicht zum Beleg %', NEW.name, NEW.nummer
      USING ERRCODE = 'check_violation';
  END IF;
  RETURN NEW;
END $$;
ALTER FUNCTION beleg.pdf_pruefen() OWNER TO ppc_migrate;
CREATE TRIGGER pdf BEFORE INSERT ON beleg.datei
  FOR EACH ROW EXECUTE FUNCTION beleg.pdf_pruefen();

-- Ablage im WORM-Speicher (Kap. 06 Ebene 3, Kap. 40 D4): eine Zeile je
-- abgelegtem Objekt, nur INSERT.
CREATE TABLE beleg.archiv (
    nummer     text    NOT NULL,
    name       text    NOT NULL,
    schluessel text    NOT NULL UNIQUE CHECK (length(schluessel) BETWEEN 1 AND 300),
    version    text,
    sha256     bytea   NOT NULL CHECK (length(sha256) = 32),
    bis        text    NOT NULL,
    abgelegt   timestamptz NOT NULL,
    PRIMARY KEY (nummer, name),
    FOREIGN KEY (nummer, name) REFERENCES beleg.datei (nummer, name)
);
ALTER TABLE beleg.archiv OWNER TO ppc_migrate;

-- Unveränderlich.
CREATE TRIGGER kein_update BEFORE UPDATE OR DELETE ON beleg.beleg
  FOR EACH ROW EXECUTE FUNCTION schutz.unveraenderlich();
CREATE TRIGGER kein_truncate BEFORE TRUNCATE ON beleg.beleg
  FOR EACH STATEMENT EXECUTE FUNCTION schutz.unveraenderlich();
CREATE TRIGGER kein_update BEFORE UPDATE OR DELETE ON beleg.datei
  FOR EACH ROW EXECUTE FUNCTION schutz.unveraenderlich();
CREATE TRIGGER kein_truncate BEFORE TRUNCATE ON beleg.datei
  FOR EACH STATEMENT EXECUTE FUNCTION schutz.unveraenderlich();
CREATE TRIGGER kein_update BEFORE UPDATE OR DELETE ON beleg.archiv
  FOR EACH ROW EXECUTE FUNCTION schutz.unveraenderlich();
CREATE TRIGGER kein_truncate BEFORE TRUNCATE ON beleg.archiv
  FOR EACH STATEMENT EXECUTE FUNCTION schutz.unveraenderlich();

-- Rechte: ppc_core legt ab, ppc_verify liest; niemand ändert.
REVOKE ALL ON beleg.beleg, beleg.datei, beleg.archiv FROM PUBLIC;
GRANT SELECT, INSERT ON beleg.beleg, beleg.datei, beleg.archiv TO ppc_core;
GRANT SELECT ON beleg.beleg, beleg.datei, beleg.archiv TO ppc_verify;
