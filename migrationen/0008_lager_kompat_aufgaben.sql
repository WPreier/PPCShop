-- 0008 Läger, Kompatibilitätsmerkmale, offene Punkte
-- (ShopPlan Kap. 05 Schemas katalog/lager/aufgabe, Kap. 07 Kompatibilität,
-- Kap. 38, Kap. 47 G-04, Kap. 48 §2 offene Punkte und §3 Lagerregel).
--
-- Mengen sind ganze Stück. Rollen: ppc_core pflegt alles; ppc_verify liest.
-- Nichts wird gelöscht: Bestand bleibt als Zeile mit 0, Reservierungen und
-- offene Punkte enden mit einem Status.

INSERT INTO journal.typ (name, schema_version_max, nur_information) VALUES
    ('RESERVIERUNG_ANGELEGT', 1, true),        -- eigener Bestand für einen Vorgang, mit Ablauf (G-04)
    ('RESERVIERUNG_FEST', 1, true),            -- Reservierung wird feste Zuordnung (Auftrag angenommen)
    ('RESERVIERUNG_FREIGEGEBEN', 1, true),     -- frei durch Ablauf, Rückzug oder Storno
    ('LIEFERANTENBESTELLUNG_ANGELEGT', 1, false); -- Nachbestellung bestätigt (Kap. 48 §3.3)

-- ------------------------------------------------------------- Katalog
-- Art des Artikels: nur Ware hat Lagerregeln (Kap. 48 §3.1). Kategorie und
-- Merkmale nach der Merkmalsvorlage (SV-11, Crate ppc-kompat); gefiltert
-- wird über den GIN-Index (Kap. 05 „Volltextsuche und Filter“).
ALTER TABLE katalog.artikel
    ADD COLUMN art text NOT NULL DEFAULT 'ware'
        CHECK (art IN ('ware', 'dienstleistung', 'abo', 'paket')),
    ADD COLUMN kategorie text CHECK (kategorie ~ '^[a-z][a-z0-9_]{1,39}$'),
    ADD COLUMN merkmale jsonb NOT NULL DEFAULT '{}'::jsonb
        CHECK (jsonb_typeof(merkmale) = 'object' AND pg_column_size(merkmale) <= 16384);
CREATE INDEX artikel_merkmale ON katalog.artikel USING gin (merkmale jsonb_path_ops);
CREATE INDEX artikel_kategorie ON katalog.artikel (kategorie) WHERE kategorie IS NOT NULL;

-- ------------------------------------------------------------- Läger
CREATE SCHEMA lager AUTHORIZATION ppc_migrate;

-- Eigene Läger. Distributoren sind kein Lager (Kap. 42 §4): ihre
-- Verfügbarkeit steht in einkauf.angebot. verkauf = false für ein reines
-- Ersatzteil-Depot (Kap. 38 Empfehlung Wolkersdorf).
CREATE TABLE lager.lager (
    id      text PRIMARY KEY CHECK (id ~ '^[a-z0-9][a-z0-9-]{0,39}$'),
    name    text NOT NULL CHECK (length(name) BETWEEN 1 AND 200),
    verkauf boolean NOT NULL DEFAULT true,
    aktiv   boolean NOT NULL DEFAULT true
);
-- Derzeit ein Lager (SV-16).
INSERT INTO lager.lager (id, name) VALUES ('pilgersdorf', 'Lager Pilgersdorf');

CREATE TABLE lager.lagerort (
    lager_id text NOT NULL REFERENCES lager.lager (id),
    id       text NOT NULL CHECK (id ~ '^[A-Za-z0-9][A-Za-z0-9-]{0,39}$'),
    name     text NOT NULL DEFAULT '' CHECK (length(name) <= 200),
    PRIMARY KEY (lager_id, id)
);

-- Bestand je Artikel und Lagerort.
CREATE TABLE lager.bestand (
    artikelnummer text    NOT NULL REFERENCES katalog.artikel (artikelnummer),
    lager_id      text    NOT NULL,
    lagerort      text    NOT NULL,
    menge         integer NOT NULL CHECK (menge >= 0),
    geaendert     timestamptz NOT NULL,
    PRIMARY KEY (artikelnummer, lager_id, lagerort),
    FOREIGN KEY (lager_id, lagerort) REFERENCES lager.lagerort (lager_id, id)
);

-- Reservierungen (mit Ablauf, G-04) und feste Zuordnungen (ohne Ablauf,
-- nach Annahme des Auftrags). Freier Bestand = Bestand − beide.
CREATE TABLE lager.reservierung (
    id            uuid PRIMARY KEY,
    artikelnummer text    NOT NULL REFERENCES katalog.artikel (artikelnummer),
    lager_id      text    NOT NULL REFERENCES lager.lager (id),
    menge         integer NOT NULL CHECK (menge > 0),
    bezug         text    NOT NULL CHECK (length(bezug) BETWEEN 1 AND 120),
    art           text    NOT NULL DEFAULT 'reservierung' CHECK (art IN ('reservierung', 'zuordnung')),
    ablauf        timestamptz,
    status        text    NOT NULL DEFAULT 'aktiv' CHECK (status IN ('aktiv', 'freigegeben', 'abgelaufen', 'entnommen')),
    grund         text    NOT NULL DEFAULT '',
    angelegt      timestamptz NOT NULL,
    geaendert     timestamptz NOT NULL,
    event_id      uuid    NOT NULL,
    CHECK (art <> 'reservierung' OR ablauf IS NOT NULL)
);
CREATE INDEX reservierung_aktiv ON lager.reservierung (artikelnummer, lager_id) WHERE status = 'aktiv';
CREATE INDEX reservierung_ablauf ON lager.reservierung (ablauf) WHERE status = 'aktiv' AND art = 'reservierung';

-- Umlagerung zwischen Lägern: unterwegs nicht verkaufbar, aber im
-- Inventurwert (LAG-01). Innerhalb eines Lagers wird direkt umgebucht.
CREATE TABLE lager.umlagerung (
    id            uuid PRIMARY KEY,
    artikelnummer text    NOT NULL REFERENCES katalog.artikel (artikelnummer),
    von_lager     text    NOT NULL,
    von_ort       text    NOT NULL,
    nach_lager    text    NOT NULL,
    nach_ort      text    NOT NULL,
    menge         integer NOT NULL CHECK (menge > 0),
    status        text    NOT NULL DEFAULT 'unterwegs' CHECK (status IN ('unterwegs', 'eingegangen')),
    start         timestamptz NOT NULL,
    eingang       timestamptz,
    FOREIGN KEY (von_lager, von_ort) REFERENCES lager.lagerort (lager_id, id),
    FOREIGN KEY (nach_lager, nach_ort) REFERENCES lager.lagerort (lager_id, id),
    CHECK (von_lager <> nach_lager)
);

-- Lagerregel je Artikel und Lager (Kap. 48 §3.1).
CREATE TABLE lager.artikel_lagerregel (
    artikelnummer   text    NOT NULL REFERENCES katalog.artikel (artikelnummer),
    lager_id        text    NOT NULL REFERENCES lager.lager (id),
    art             text    NOT NULL CHECK (art IN ('mindestlager', 'extern_genuegt')),
    mindest         integer NOT NULL DEFAULT 0,
    ziel            integer,
    verpackungseinheit integer,
    geaendert       timestamptz NOT NULL,
    PRIMARY KEY (artikelnummer, lager_id),
    CHECK (art <> 'mindestlager' OR (mindest >= 1 AND ziel >= mindest AND verpackungseinheit >= 1)),
    CHECK (art <> 'extern_genuegt' OR (mindest = 0 AND ziel IS NULL AND verpackungseinheit IS NULL))
);

-- Lieferantenbestellungen. 0008 legt sie nur aus dem Nachbestellvorschlag an
-- (Status „angelegt“); Versand an den Lieferanten und Bestätigung kommen mit
-- A-13. Eine automatische Nachbestellung ohne Bestätigung ist aus (O-101).
CREATE TABLE einkauf.bestellung (
    id            uuid PRIMARY KEY,
    lieferant_id  text    NOT NULL REFERENCES einkauf.lieferant (id),
    artikelnummer text    NOT NULL REFERENCES katalog.artikel (artikelnummer),
    lager_id      text    NOT NULL REFERENCES lager.lager (id),
    menge         integer NOT NULL CHECK (menge > 0),
    offen         integer NOT NULL CHECK (offen >= 0),
    status        text    NOT NULL DEFAULT 'angelegt' CHECK (status IN ('angelegt', 'bestellt', 'abgeschlossen', 'storniert')),
    punkt         text,
    angelegt      timestamptz NOT NULL,
    event_id      uuid    NOT NULL,
    CHECK (offen <= menge)
);
CREATE INDEX bestellung_offen ON einkauf.bestellung (artikelnummer, lager_id) WHERE status IN ('angelegt', 'bestellt');

-- ------------------------------------------------------------- Offene Punkte
CREATE SCHEMA aufgabe AUTHORIZATION ppc_migrate;

CREATE TABLE aufgabe.zaehler (
    jahr   integer PRIMARY KEY CHECK (jahr BETWEEN 2000 AND 9999),
    letzte integer NOT NULL CHECK (letzte >= 1)
);

-- Kap. 48 §2.2. Typen aus dem Katalog im Code (Crate ppc-aufgabe).
CREATE TABLE aufgabe.punkt (
    nummer        text PRIMARY KEY CHECK (nummer ~ '^OP-[0-9]{4}-[0-9]{6}$'),
    typ           text NOT NULL CHECK (typ ~ '^[a-z_]{2,40}$'),
    bezug         text NOT NULL CHECK (length(bezug) BETWEEN 1 AND 200),
    satz          text NOT NULL CHECK (length(satz) BETWEEN 1 AND 500),
    frist         timestamptz,
    prioritaet    text NOT NULL CHECK (prioritaet IN ('normal', 'dringend', 'kritisch')),
    admin_stufe   smallint NOT NULL CHECK (admin_stufe BETWEEN 1 AND 4),
    status        text NOT NULL DEFAULT 'offen'
                  CHECK (status IN ('offen', 'in_arbeit', 'zurueckgestellt', 'erledigt', 'hinfaellig')),
    bearbeiter    text,
    zurueck_bis   date,
    daten         jsonb NOT NULL DEFAULT '{}'::jsonb CHECK (jsonb_typeof(daten) = 'object'),
    -- Warteschlange zum IT-Ticketsystem (Kap. 48 §2.3, Kap. 11)
    it_ticket_id  text CHECK (length(it_ticket_id) BETWEEN 1 AND 64),
    ticket_status text NOT NULL DEFAULT 'ausstehend'
                  CHECK (ticket_status IN ('ausstehend', 'angelegt', 'schliessen', 'geschlossen', 'entfaellt')),
    entscheidung  text NOT NULL DEFAULT '',
    grund         text NOT NULL DEFAULT '',
    angelegt      timestamptz NOT NULL,
    geaendert     timestamptz NOT NULL,
    abgeschlossen timestamptz,
    event_id      uuid NOT NULL,
    CHECK (status <> 'zurueckgestellt' OR zurueck_bis IS NOT NULL),
    CHECK ((status IN ('erledigt', 'hinfaellig')) = (abgeschlossen IS NOT NULL))
);
-- Höchstens ein offener Punkt je Typ und Bezug.
CREATE UNIQUE INDEX punkt_ein_offener ON aufgabe.punkt (typ, bezug)
    WHERE status IN ('offen', 'in_arbeit', 'zurueckgestellt');
CREATE INDEX punkt_ticket ON aufgabe.punkt (ticket_status) WHERE ticket_status IN ('ausstehend', 'schliessen');

ALTER TABLE lager.lager OWNER TO ppc_migrate;
ALTER TABLE lager.lagerort OWNER TO ppc_migrate;
ALTER TABLE lager.bestand OWNER TO ppc_migrate;
ALTER TABLE lager.reservierung OWNER TO ppc_migrate;
ALTER TABLE lager.umlagerung OWNER TO ppc_migrate;
ALTER TABLE lager.artikel_lagerregel OWNER TO ppc_migrate;
ALTER TABLE einkauf.bestellung OWNER TO ppc_migrate;
ALTER TABLE aufgabe.zaehler OWNER TO ppc_migrate;
ALTER TABLE aufgabe.punkt OWNER TO ppc_migrate;

-- Rechte: nichts für PUBLIC, kein DELETE.
REVOKE ALL ON ALL TABLES IN SCHEMA lager, aufgabe FROM PUBLIC;
REVOKE ALL ON einkauf.bestellung FROM PUBLIC;
GRANT USAGE ON SCHEMA lager, aufgabe TO ppc_core, ppc_verify;
GRANT SELECT, INSERT, UPDATE ON ALL TABLES IN SCHEMA lager, aufgabe TO ppc_core;
GRANT SELECT, INSERT, UPDATE ON einkauf.bestellung TO ppc_core;
GRANT SELECT ON ALL TABLES IN SCHEMA lager, aufgabe TO ppc_verify;
GRANT SELECT ON einkauf.bestellung TO ppc_verify;
