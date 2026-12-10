-- 0007 Katalog, Einkauf, Preis (ShopPlan Kap. 05, 07, 35 SV-09, 47 A-25/A-26, 48 §4).
--
-- Mengengerüst (Wolfgang 5.12.2026): bis 1000 Artikel mit je bis zu 10 Bildern
-- und einer 3D-Ansicht, bis 10 Preisupdates je Tag von Distributoren.
--
-- Beträge: Einkauf in Zehntausendstel Euro (Spalten *_e4), Verkauf in Cent,
-- Prozentsätze in Basispunkten (*_bp, 100 % = 10000). Kein Gleitkomma.
--
-- Rollen: ppc_core pflegt Katalog und Preise; ppc_feed liest Preislisten der
-- Distributoren ein und darf nur das Staging (einkauf.lauf, einkauf.angebot)
-- schreiben (eigener Systembenutzer, Kap. 07 „Sicherheit“).

DO $$
BEGIN
  IF NOT EXISTS (SELECT 1 FROM pg_roles WHERE rolname = 'ppc_feed') THEN
    BEGIN
      CREATE ROLE ppc_feed LOGIN;
    EXCEPTION WHEN duplicate_object OR unique_violation THEN
      NULL;
    END;
  END IF;
END $$;

INSERT INTO journal.typ (name, schema_version_max, nur_information) VALUES
    ('ARTIKEL_ANGELEGT', 1, true),        -- Artikelnummer, GTIN, Hersteller, Gruppe
    ('ARTIKEL_GEAENDERT', 1, true),       -- geänderte Felder, Medien (Hashes in doc_sha256)
    ('PREISLISTE_EINGELESEN', 1, true),   -- Lauf, Lieferant, Zeilen, Datei-Hash in doc_sha256
    ('PREISLISTE_VERWORFEN', 1, true),    -- Lauf, Lieferant, Grund; alter Stand bleibt
    ('ZUORDNUNG_BESTAETIGT', 1, true),    -- Händlerartikel ↔ Artikel
    ('PREIS_VORGESCHLAGEN', 1, true),     -- Vorschlag zur Freigabe (A-26) mit Gründen
    ('PREIS_VERWORFEN', 1, true),         -- Vorschlag verworfen oder ersetzt
    ('BESTELLBARKEIT_GEAENDERT', 1, true); -- bestellbar / vorübergehend nicht bestellbar (O-94)

CREATE SCHEMA katalog AUTHORIZATION ppc_migrate;
CREATE SCHEMA einkauf AUTHORIZATION ppc_migrate;
CREATE SCHEMA preis   AUTHORIZATION ppc_migrate;

-- Kennungen in Kleinbuchstaben (Lieferanten, Hersteller, Gruppen): '^[a-z0-9][a-z0-9-]{0,39}$'.
-- Bewusst kein DOMAIN-Typ: Parameter vom Typ text passen so ohne Umwandlung.

-- Hersteller mit den Angaben nach GPSR Art. 19 (Kap. 07 „Produktdaten“).
CREATE TABLE katalog.hersteller (
    id                text PRIMARY KEY CHECK (id ~ '^[a-z0-9][a-z0-9-]{0,39}$'),
    name              text NOT NULL CHECK (length(name) BETWEEN 1 AND 200),
    marke             text CHECK (length(marke) <= 200),
    land              text NOT NULL CHECK (land ~ '^[A-Z]{2}$'),
    postanschrift     text CHECK (length(postanschrift) <= 500),
    email             text CHECK (email ~ '^[^@\s]+@[^@\s]+$'),
    -- verantwortliche Person in der EU, falls der Hersteller außerhalb sitzt
    eu_name           text CHECK (length(eu_name) <= 200),
    eu_land           text CHECK (eu_land ~ '^[A-Z]{2}$'),
    eu_postanschrift  text CHECK (length(eu_postanschrift) <= 500),
    eu_email          text CHECK (eu_email ~ '^[^@\s]+@[^@\s]+$')
);

-- Artikelgruppe mit Kalkulationsregel (Kap. 07 „Rabatte und Aufschläge“).
CREATE TABLE katalog.artikelgruppe (
    id                  text PRIMARY KEY CHECK (id ~ '^[a-z0-9][a-z0-9-]{0,39}$'),
    name                text NOT NULL CHECK (length(name) BETWEEN 1 AND 200),
    aufschlag_bp        integer NOT NULL CHECK (aufschlag_bp BETWEEN 0 AND 100000),
    rabatt_bp           integer NOT NULL DEFAULT 0 CHECK (rabatt_bp BETWEEN 0 AND 9000),
    mindestaufschlag_bp integer NOT NULL CHECK (mindestaufschlag_bp BETWEEN 0 AND 100000),
    ust_bp              integer NOT NULL DEFAULT 2000 CHECK (ust_bp BETWEEN 0 AND 5000),
    rundung             text NOT NULL DEFAULT 'neun90' CHECK (rundung IN ('neun90', 'komma90', 'cent'))
);

CREATE TABLE katalog.artikel (
    artikelnummer       text PRIMARY KEY CHECK (artikelnummer ~ '^A-[0-9]{6}$'),
    gtin                text UNIQUE CHECK (gtin ~ '^([0-9]{8}|[0-9]{12,14})$'),
    hersteller_id       text NOT NULL REFERENCES katalog.hersteller (id),
    mpn                 text CHECK (length(mpn) BETWEEN 1 AND 80),
    name                text NOT NULL CHECK (length(name) BETWEEN 1 AND 200),
    beschreibung        text NOT NULL DEFAULT '' CHECK (length(beschreibung) <= 20000),
    gruppe_id           text NOT NULL REFERENCES katalog.artikelgruppe (id),
    -- Abweichungen von der Gruppe (NULL = Gruppenwert)
    aufschlag_bp        integer CHECK (aufschlag_bp BETWEEN 0 AND 100000),
    produktrabatt_bp    integer NOT NULL DEFAULT 0 CHECK (produktrabatt_bp BETWEEN 0 AND 9000),
    mindestaufschlag_bp integer CHECK (mindestaufschlag_bp BETWEEN 0 AND 100000),
    -- Kosten je Einheit, die nicht vom Lieferanten kommen (Kap. 07 Gestehungspreis)
    zoll_e4             bigint NOT NULL DEFAULT 0 CHECK (zoll_e4 >= 0),
    paketabgabe_e4      bigint NOT NULL DEFAULT 0 CHECK (paketabgabe_e4 >= 0),
    status              text NOT NULL DEFAULT 'entwurf' CHECK (status IN ('entwurf', 'aktiv', 'ausgelaufen')),
    angelegt            timestamptz NOT NULL DEFAULT clock_timestamp(),
    geaendert           timestamptz NOT NULL DEFAULT clock_timestamp(),
    UNIQUE (hersteller_id, mpn)
);

-- Medien: bis zu 10 Bilder (Position 1 bis 10) und genau eine 3D-Ansicht
-- (Position 1). Die Grenzen hält der Primärschlüssel zusammen mit den CHECKs.
-- Die Datei liegt inhaltsadressiert unter medien/<sha256>.<endung>.
CREATE TABLE katalog.medium (
    artikelnummer text     NOT NULL REFERENCES katalog.artikel (artikelnummer),
    art           text     NOT NULL CHECK (art IN ('bild', 'modell_3d')),
    position      smallint NOT NULL CHECK (position BETWEEN 1 AND 10),
    sha256        bytea    NOT NULL CHECK (length(sha256) = 32),
    mime          text     NOT NULL CHECK (mime IN ('image/avif', 'image/webp', 'image/jpeg', 'image/png', 'model/gltf-binary')),
    bytes         integer  NOT NULL CHECK (bytes > 0),
    breite        integer  CHECK (breite > 0),
    hoehe         integer  CHECK (hoehe > 0),
    alt_text      text     NOT NULL CHECK (length(alt_text) BETWEEN 1 AND 300),
    PRIMARY KEY (artikelnummer, art, position),
    CHECK (art <> 'modell_3d' OR (position = 1 AND mime = 'model/gltf-binary')),
    CHECK (art <> 'bild' OR mime <> 'model/gltf-binary')
);

-- Lieferanten (Distributoren) mit Kategorie (Kap. 48 §4.1: kleiner = besser;
-- 100 bevorzugt, 200 nur wenn nötig, 300 vermeiden) und Feed-Format.
CREATE TABLE einkauf.lieferant (
    id               text PRIMARY KEY CHECK (id ~ '^[a-z0-9][a-z0-9-]{0,39}$'),
    name             text NOT NULL CHECK (length(name) BETWEEN 1 AND 200),
    kategorie        smallint NOT NULL DEFAULT 100 CHECK (kategorie BETWEEN 1 AND 999),
    gesperrt         boolean NOT NULL DEFAULT false,
    intervall_min    integer NOT NULL DEFAULT 60 CHECK (intervall_min BETWEEN 5 AND 10080),
    transport_e4     bigint NOT NULL DEFAULT 0 CHECK (transport_e4 >= 0),
    format           jsonb NOT NULL CHECK (jsonb_typeof(format) = 'object')
);

-- Kategorie je Artikel abweichend (z. B. ein Distributor ist für Drucker zu vermeiden).
CREATE TABLE einkauf.kategorie_artikel (
    lieferant_id  text NOT NULL REFERENCES einkauf.lieferant (id),
    artikelnummer text NOT NULL REFERENCES katalog.artikel (artikelnummer),
    kategorie     smallint NOT NULL CHECK (kategorie BETWEEN 1 AND 999),
    PRIMARY KEY (lieferant_id, artikelnummer)
);

-- Ein Lauf je eingelesener Preisliste; die Rohdatei liegt mit ihrem Hash im Archiv.
CREATE TABLE einkauf.lauf (
    id            uuid PRIMARY KEY,
    lieferant_id  text NOT NULL REFERENCES einkauf.lieferant (id),
    zeitpunkt     timestamptz NOT NULL DEFAULT clock_timestamp(),
    datei_sha256  bytea NOT NULL CHECK (length(datei_sha256) = 32),
    zeilen        integer NOT NULL CHECK (zeilen >= 0),
    status        text NOT NULL CHECK (status IN ('uebernommen', 'verworfen')),
    grund         text NOT NULL DEFAULT ''
);
CREATE INDEX lauf_lieferant ON einkauf.lauf (lieferant_id, zeitpunkt DESC);

-- Staging: letzter Stand je Händlerartikel.
CREATE TABLE einkauf.angebot (
    lieferant_id          text NOT NULL REFERENCES einkauf.lieferant (id),
    haendlernummer        text NOT NULL CHECK (length(haendlernummer) BETWEEN 1 AND 80),
    gtin                  text CHECK (gtin ~ '^([0-9]{8}|[0-9]{12,14})$'),
    mpn                   text CHECK (length(mpn) <= 80),
    bezeichnung           text NOT NULL DEFAULT '' CHECK (length(bezeichnung) <= 500),
    ek_netto_e4           bigint NOT NULL CHECK (ek_netto_e4 >= 0),
    zuschlaege_e4         bigint NOT NULL DEFAULT 0 CHECK (zuschlaege_e4 >= 0),
    rabatte_e4            bigint NOT NULL DEFAULT 0 CHECK (rabatte_e4 >= 0),
    bestand               integer NOT NULL CHECK (bestand >= 0),
    lieferzeit_tage       integer NOT NULL CHECK (lieferzeit_tage BETWEEN 0 AND 365),
    lieferzeit_bestaetigt boolean NOT NULL DEFAULT false,
    stand                 timestamptz NOT NULL,
    lauf_id               uuid NOT NULL REFERENCES einkauf.lauf (id),
    PRIMARY KEY (lieferant_id, haendlernummer)
);
CREATE INDEX angebot_gtin ON einkauf.angebot (gtin);

-- Zuordnung Händlerartikel ↔ Artikel; nur bestätigte zählen (Kap. 07, Kap. 48).
CREATE TABLE einkauf.zuordnung (
    lieferant_id   text NOT NULL REFERENCES einkauf.lieferant (id),
    haendlernummer text NOT NULL,
    artikelnummer  text NOT NULL REFERENCES katalog.artikel (artikelnummer),
    bestaetigt     boolean NOT NULL DEFAULT false,
    bestaetigt_von text,
    bestaetigt_am  timestamptz,
    PRIMARY KEY (lieferant_id, haendlernummer),
    CHECK (NOT bestaetigt OR (bestaetigt_von IS NOT NULL AND bestaetigt_am IS NOT NULL))
);
CREATE INDEX zuordnung_artikel ON einkauf.zuordnung (artikelnummer);

-- Veröffentlichter Preis je Artikel (brutto Österreich) mit Referenzpreis für
-- die ±5-%-Regel. Jede Änderung zählt die Version hoch und meldet sich per
-- NOTIFY ppc_preis, damit ppc-core den Preis-Cache leert (A-25).
CREATE TABLE preis.aktuell (
    artikelnummer        text PRIMARY KEY REFERENCES katalog.artikel (artikelnummer),
    version              bigint NOT NULL CHECK (version >= 1),
    brutto_cent          bigint NOT NULL CHECK (brutto_cent > 0),
    netto_cent           bigint NOT NULL CHECK (netto_cent > 0),
    ust_bp               integer NOT NULL,
    gestehung_e4         bigint NOT NULL CHECK (gestehung_e4 > 0),
    lieferant_id         text REFERENCES einkauf.lieferant (id),
    referenz_brutto_cent bigint NOT NULL CHECK (referenz_brutto_cent > 0),
    veroeffentlicht      timestamptz NOT NULL,
    event_id             uuid NOT NULL,
    bestellbar           boolean NOT NULL DEFAULT true,
    sperrgrund           text NOT NULL DEFAULT ''
);

-- Preisverlauf für den 30-Tage-Tiefstpreis (§ 9a PrAG) und die Nachvollziehbarkeit.
CREATE TABLE preis.verlauf (
    artikelnummer text NOT NULL REFERENCES katalog.artikel (artikelnummer),
    version       bigint NOT NULL,
    ab            timestamptz NOT NULL,
    brutto_cent   bigint NOT NULL CHECK (brutto_cent > 0),
    PRIMARY KEY (artikelnummer, version)
);

-- Vorschläge zur manuellen Freigabe (A-26). Je Artikel höchstens ein offener.
CREATE TABLE preis.vorschlag (
    id              uuid PRIMARY KEY,
    artikelnummer   text NOT NULL REFERENCES katalog.artikel (artikelnummer),
    angelegt        timestamptz NOT NULL DEFAULT clock_timestamp(),
    frist           timestamptz NOT NULL,
    brutto_cent     bigint NOT NULL,
    netto_cent      bigint NOT NULL,
    gestehung_e4    bigint NOT NULL,
    lieferant_id    text REFERENCES einkauf.lieferant (id),
    kalkulation     jsonb NOT NULL,
    gruende         jsonb NOT NULL CHECK (jsonb_typeof(gruende) = 'array'),
    status          text NOT NULL DEFAULT 'offen' CHECK (status IN ('offen', 'freigegeben', 'verworfen', 'ersetzt')),
    entschieden_am  timestamptz,
    entschieden_von text,
    event_id        uuid NOT NULL
);
CREATE UNIQUE INDEX vorschlag_ein_offener ON preis.vorschlag (artikelnummer) WHERE status = 'offen';

-- Staffelpreise erst ab 11 Stück (SV-09), je Artikel oder je Gruppe.
CREATE TABLE preis.staffel (
    artikelnummer text REFERENCES katalog.artikel (artikelnummer),
    gruppe_id     text REFERENCES katalog.artikelgruppe (id),
    ab_menge      integer NOT NULL CHECK (ab_menge >= 11),
    rabatt_bp     integer NOT NULL CHECK (rabatt_bp BETWEEN 1 AND 9000),
    CHECK ((artikelnummer IS NULL) <> (gruppe_id IS NULL)),
    UNIQUE (artikelnummer, gruppe_id, ab_menge)
);

CREATE FUNCTION preis.melden() RETURNS trigger
LANGUAGE plpgsql
SET search_path = pg_catalog, pg_temp
AS $$
BEGIN
  PERFORM pg_notify('ppc_preis', NEW.artikelnummer || ':' || NEW.version);
  RETURN NEW;
END $$;
ALTER FUNCTION preis.melden() OWNER TO ppc_migrate;
CREATE TRIGGER melden AFTER INSERT OR UPDATE ON preis.aktuell
    FOR EACH ROW EXECUTE FUNCTION preis.melden();

ALTER TABLE katalog.hersteller OWNER TO ppc_migrate;
ALTER TABLE katalog.artikelgruppe OWNER TO ppc_migrate;
ALTER TABLE katalog.artikel OWNER TO ppc_migrate;
ALTER TABLE katalog.medium OWNER TO ppc_migrate;
ALTER TABLE einkauf.lieferant OWNER TO ppc_migrate;
ALTER TABLE einkauf.kategorie_artikel OWNER TO ppc_migrate;
ALTER TABLE einkauf.lauf OWNER TO ppc_migrate;
ALTER TABLE einkauf.angebot OWNER TO ppc_migrate;
ALTER TABLE einkauf.zuordnung OWNER TO ppc_migrate;
ALTER TABLE preis.aktuell OWNER TO ppc_migrate;
ALTER TABLE preis.verlauf OWNER TO ppc_migrate;
ALTER TABLE preis.vorschlag OWNER TO ppc_migrate;
ALTER TABLE preis.staffel OWNER TO ppc_migrate;

-- Rechte: nichts für PUBLIC; kein DELETE außer bei Medien (Austausch der Bilder)
-- und Staffeln. Preise, Verlauf und Läufe werden nie gelöscht.
REVOKE ALL ON ALL TABLES IN SCHEMA katalog, einkauf, preis FROM PUBLIC;
GRANT USAGE ON SCHEMA katalog, einkauf, preis TO ppc_core, ppc_verify;
GRANT USAGE ON SCHEMA katalog, einkauf TO ppc_feed;
GRANT USAGE ON SCHEMA journal TO ppc_feed;
GRANT SELECT, INSERT, UPDATE ON ALL TABLES IN SCHEMA katalog, preis TO ppc_core;
GRANT DELETE ON katalog.medium, preis.staffel TO ppc_core;
GRANT SELECT, INSERT, UPDATE ON einkauf.lieferant, einkauf.kategorie_artikel, einkauf.zuordnung TO ppc_core;
GRANT SELECT ON einkauf.lauf, einkauf.angebot TO ppc_core;
GRANT SELECT ON ALL TABLES IN SCHEMA katalog, einkauf, preis TO ppc_verify;
GRANT SELECT ON einkauf.lieferant TO ppc_feed;
GRANT SELECT, INSERT ON einkauf.lauf TO ppc_feed;
GRANT SELECT, INSERT, UPDATE ON einkauf.angebot TO ppc_feed;
GRANT SELECT ON journal.typ TO ppc_feed;
GRANT EXECUTE ON FUNCTION journal.buchen(uuid, text, smallint, date, text, bytea, text, uuid, text, timestamptz, text, text, uuid, bytea[])
  TO ppc_feed;
