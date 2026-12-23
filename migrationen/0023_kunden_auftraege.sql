-- 0023 Kunden und Aufträge auf Rechnung
-- (ShopPlan Kap. 05 Schemas kunde/auftrag, Kap. 20 Kundenkonto, Kap. 35 SV-05,
-- Kap. 39 Datenklassen, Kap. 42 §5, Kap. 47 A-05 bis A-08, Kap. 53 Phase 1).
--
-- Trennung nach Kap. 39: alles, was eine Person benennt, liegt in kunde.*,
-- preis.kundenkondition und auftrag.angaben und kann beim Löschantrag weg.
-- auftrag.bestellung, .position und .freigabe kennen nur die Kundennummer.
-- Die Datenklasse steht je Tabelle im Kommentar (Kap. 39: ohne Angabe keine
-- neue Tabelle); der Test ppc-kunde/tests prüft das.
--
-- Die ShopLab-Tabellen katalog.lab_* und portal.* bleiben unberührt.

-- Bestellungen bekommen einen eigenen lückenlosen Nummernkreis.
INSERT INTO beleg.kreis (kreis, bezeichnung) VALUES ('BE', 'Bestellung');

CREATE SCHEMA kunde AUTHORIZATION ppc_migrate;
CREATE SCHEMA kunde_gesperrt AUTHORIZATION ppc_migrate;
CREATE SCHEMA auftrag AUTHORIZATION ppc_migrate;

-- ------------------------------------------------------------- Kunde
-- Die Kundennummer (k-10001 …) kommt aus dem Nummernregister (0017) und ist
-- zugleich der customer_ref des Journals. Direktkunde ist die persönliche
-- Freigabe durch PPC und unabhängig von Firma oder Privat (Kap. 53).
CREATE TABLE kunde.konto (
    kundennummer       text PRIMARY KEY REFERENCES katalog.customer_ref (id),
    art                text NOT NULL CHECK (art IN ('firma', 'privat')),
    direktkunde        boolean NOT NULL,
    name               text NOT NULL CHECK (length(name) BETWEEN 1 AND 200),
    uid                text CHECK (uid ~ '^[A-Z]{2}[A-Z0-9]{2,12}$'),
    bestaetigt_weg     text CHECK (bestaetigt_weg IN ('ADMIN', 'WHATSAPP', 'KI_ANRUF', 'UID')),
    bestaetigt_am      timestamptz,
    -- Konditionen, gesetzt mit Admin-Stufe 3 (KUNDENREGEL_GEAENDERT)
    rechnungskauf      boolean NOT NULL DEFAULT false,
    sofortannahme      boolean NOT NULL DEFAULT false,
    bestellgrenze_cent bigint  NOT NULL DEFAULT 100000 CHECK (bestellgrenze_cent >= 0),
    zahlungsziel_tage  integer NOT NULL DEFAULT 14 CHECK (zahlungsziel_tage BETWEEN 0 AND 365),
    skonto_bp          integer NOT NULL DEFAULT 0 CHECK (skonto_bp BETWEEN 0 AND 1000),
    skonto_tage        integer NOT NULL DEFAULT 0,
    -- gemeinsames Monatsbudget der Firma (SV-05); NULL = keines
    budget_monat_cent  bigint CHECK (budget_monat_cent >= 0),
    gesperrt_grund     text CHECK (gesperrt_grund IN ('zahlungsverzug', 'pruefung', 'missbrauch', 'kundenwunsch')),
    gesperrt_seit      timestamptz,
    angelegt           timestamptz NOT NULL,
    geaendert          timestamptz NOT NULL,
    CHECK (art = 'firma' OR (uid IS NULL AND budget_monat_cent IS NULL)),
    CHECK ((bestaetigt_weg IS NULL) = (bestaetigt_am IS NULL)),
    CHECK ((gesperrt_grund IS NULL) = (gesperrt_seit IS NULL)),
    CHECK (NOT sofortannahme OR rechnungskauf),
    CHECK ((skonto_bp = 0) = (skonto_tage = 0) AND skonto_tage BETWEEN 0 AND zahlungsziel_tage)
);
CREATE UNIQUE INDEX konto_uid ON kunde.konto (uid) WHERE uid IS NOT NULL;
COMMENT ON TABLE kunde.konto IS 'Datenklasse B; Frist: bis Löschantrag oder Inaktivität (Kap. 39 Regeln 3 und 4)';

-- Benutzer eines Kontos. Freigaberecht = Merkmal „Entscheider“ (Kap. 20).
CREATE TABLE kunde.benutzer (
    id                uuid PRIMARY KEY,
    kundennummer      text NOT NULL REFERENCES kunde.konto (kundennummer),
    name              text NOT NULL CHECK (length(name) BETWEEN 1 AND 200),
    email             text NOT NULL CHECK (length(email) <= 254 AND email ~ '^[^@\s]+@[^@\s]+$'),
    rolle             text NOT NULL CHECK (rolle IN ('inhaber', 'admin', 'besteller', 'buchhaltung', 'leser')),
    freigaberecht     boolean NOT NULL DEFAULT false,
    freigabe_seit     timestamptz,
    freigabe_von      text CHECK (length(freigabe_von) BETWEEN 1 AND 120),
    -- Monatsbudget (SV-05): NULL = ohne Budget, 0 = jede Bestellung braucht Freigabe
    budget_monat_cent bigint CHECK (budget_monat_cent >= 0),
    aktiv             boolean NOT NULL DEFAULT true,
    angelegt          timestamptz NOT NULL,
    CHECK (rolle <> 'leser' OR NOT freigaberecht),
    CHECK (freigaberecht = (freigabe_seit IS NOT NULL AND freigabe_von IS NOT NULL))
);
CREATE UNIQUE INDEX benutzer_email ON kunde.benutzer (kundennummer, lower(email));
CREATE UNIQUE INDEX benutzer_ein_inhaber ON kunde.benutzer (kundennummer) WHERE rolle = 'inhaber';
COMMENT ON TABLE kunde.benutzer IS 'Datenklasse B; Frist: wie kunde.konto';

CREATE TABLE kunde.adresse (
    id           uuid PRIMARY KEY,
    kundennummer text NOT NULL REFERENCES kunde.konto (kundennummer),
    art          text NOT NULL CHECK (art IN ('rechnung', 'lieferung')),
    name         text NOT NULL CHECK (length(name) BETWEEN 1 AND 200),
    zusatz       text NOT NULL DEFAULT '' CHECK (length(zusatz) <= 200),
    strasse      text NOT NULL CHECK (length(strasse) BETWEEN 1 AND 200),
    plz          text NOT NULL CHECK (length(plz) BETWEEN 1 AND 20),
    ort          text NOT NULL CHECK (length(ort) BETWEEN 1 AND 100),
    land         text NOT NULL CHECK (land ~ '^[A-Z]{2}$'),
    aktiv        boolean NOT NULL DEFAULT true
);
CREATE INDEX adresse_kunde ON kunde.adresse (kundennummer);
COMMENT ON TABLE kunde.adresse IS 'Datenklasse B; Frist: wie kunde.konto';

-- Kundenkonditionen: Rabatt für alles, je Gruppe oder je Artikel; oder ein
-- vereinbarter Festpreis je Artikel. Der Mindestaufschlag bleibt immer die Grenze.
CREATE TABLE preis.kundenkondition (
    kundennummer        text NOT NULL REFERENCES kunde.konto (kundennummer),
    artikelnummer       text REFERENCES katalog.artikel (artikelnummer),
    gruppe_id           text REFERENCES katalog.artikelgruppe (id),
    rabatt_bp           integer CHECK (rabatt_bp BETWEEN 1 AND 9000),
    festpreis_netto_cent bigint CHECK (festpreis_netto_cent > 0),
    CHECK (artikelnummer IS NULL OR gruppe_id IS NULL),
    CHECK ((rabatt_bp IS NULL) <> (festpreis_netto_cent IS NULL)),
    CHECK (festpreis_netto_cent IS NULL OR artikelnummer IS NOT NULL),
    UNIQUE NULLS NOT DISTINCT (kundennummer, artikelnummer, gruppe_id)
);
COMMENT ON TABLE preis.kundenkondition IS 'Datenklasse B; Frist: wie kunde.konto';

-- Kap. 39 Regel 6: was wann gelöscht wurde, ohne Personendaten. Nach einer
-- Wiederherstellung aus einer Sicherung wird das Register nachgespielt.
CREATE TABLE kunde.loeschregister (
    kundennummer   text PRIMARY KEY REFERENCES katalog.customer_ref (id),
    zeitpunkt      timestamptz NOT NULL,
    umfang         jsonb NOT NULL CHECK (jsonb_typeof(umfang) = 'object'),
    anfrage_sha256 bytea NOT NULL CHECK (length(anfrage_sha256) = 32),
    gesperrt_bis   date,
    event_id       uuid NOT NULL UNIQUE
);
COMMENT ON TABLE kunde.loeschregister IS 'Datenklasse A; Frist: 7 Jahre ab Jahresende, dazu WORM-Speicher (Kap. 39 Regel 6)';

-- Kap. 39 Regel 3: Zuordnung Kundennummer → Kunde nach dem Löschantrag, bis
-- zum Ende der längsten Belegfrist. Nur für Steuer, Prüfung, Gewährleistung
-- und Rechtsansprüche. ppc_core schreibt hinein, liest aber nur die Frist.
CREATE TABLE kunde_gesperrt.zuordnung (
    kundennummer text PRIMARY KEY REFERENCES katalog.customer_ref (id),
    daten        jsonb NOT NULL CHECK (jsonb_typeof(daten) = 'object'),
    gesperrt_am  timestamptz NOT NULL,
    frist_bis    date NOT NULL
);
COMMENT ON TABLE kunde_gesperrt.zuordnung IS 'Datenklasse A; Frist: Spalte frist_bis (Kap. 39 Regel 3)';

CREATE FUNCTION kunde_gesperrt.frist_pruefen() RETURNS trigger
LANGUAGE plpgsql
SET search_path = pg_catalog, pg_temp
AS $$
BEGIN
  IF OLD.frist_bis >= current_date THEN
    RAISE EXCEPTION 'Zuordnung % ist bis % gesperrt', OLD.kundennummer, OLD.frist_bis
      USING ERRCODE = 'check_violation';
  END IF;
  RETURN OLD;
END $$;
ALTER FUNCTION kunde_gesperrt.frist_pruefen() OWNER TO ppc_migrate;
CREATE TRIGGER frist BEFORE DELETE ON kunde_gesperrt.zuordnung
    FOR EACH ROW EXECUTE FUNCTION kunde_gesperrt.frist_pruefen();
CREATE TRIGGER kein_update BEFORE UPDATE ON kunde_gesperrt.zuordnung
    FOR EACH ROW EXECUTE FUNCTION schutz.unveraenderlich();
CREATE TRIGGER kein_truncate BEFORE TRUNCATE ON kunde_gesperrt.zuordnung
    FOR EACH STATEMENT EXECUTE FUNCTION schutz.unveraenderlich();

-- ------------------------------------------------------------- Auftrag
-- Eine Zeile je Bestellung (Vertragszustand, Kap. 42 §6). Zahlung, Lieferung
-- und Rechnung führen ihre Module; offen_cent senkt der Bankabgleich (AP-7).
-- Bis dahin zählt der ganze Betrag zur kumulierten Bestellgrenze (K-19).
CREATE TABLE auftrag.bestellung (
    nummer            text PRIMARY KEY CHECK (nummer ~ '^BE-[0-9]{4}-[0-9]{6}$'),
    kundennummer      text NOT NULL REFERENCES katalog.customer_ref (id),
    kundenart         text NOT NULL CHECK (kundenart IN ('firma', 'privat')),
    -- Benutzer des Kunden; ohne Fremdschlüssel, weil er löschbar ist.
    benutzer_id       uuid,
    -- von PPC im Auftrag des Kunden erfasst (Kap. 53 Phase 1)
    erfasst_von       text CHECK (length(erfasst_von) BETWEEN 1 AND 120),
    -- Schlüssel des Bestellbuttons: zweimal abgeschickt ergibt eine Bestellung (G-01)
    schluessel        uuid NOT NULL UNIQUE,
    kassenstand       jsonb NOT NULL CHECK (jsonb_typeof(kassenstand) = 'object'),
    pruefsumme        bytea NOT NULL CHECK (length(pruefsumme) = 32),
    bestaetigungen    text[] NOT NULL,
    zahlart           text NOT NULL CHECK (zahlart = 'rechnung'),
    zahlungsziel_tage integer NOT NULL CHECK (zahlungsziel_tage >= 0),
    skonto_bp         integer NOT NULL CHECK (skonto_bp >= 0),
    skonto_tage       integer NOT NULL CHECK (skonto_tage >= 0),
    lieferland        text NOT NULL CHECK (lieferland ~ '^[A-Z]{2}$'),
    netto_cent        bigint NOT NULL CHECK (netto_cent > 0),
    steuer_cent       bigint NOT NULL CHECK (steuer_cent >= 0),
    brutto_cent       bigint NOT NULL CHECK (brutto_cent = netto_cent + steuer_cent),
    offen_cent        bigint NOT NULL CHECK (offen_cent BETWEEN 0 AND brutto_cent),
    status            text NOT NULL CHECK (status IN ('wartet_firma', 'wartet_ppc', 'angenommen',
                          'abgeschlossen', 'zurueckgezogen', 'erloschen', 'storniert')),
    erlischt_am       timestamptz,
    datum             date NOT NULL,
    eingegangen       timestamptz NOT NULL,
    angenommen        timestamptz,
    beendet           timestamptz,
    event_id          uuid NOT NULL UNIQUE,
    CHECK (benutzer_id IS NOT NULL OR erfasst_von IS NOT NULL),
    CHECK ((status IN ('wartet_firma', 'wartet_ppc')) = (erlischt_am IS NOT NULL)),
    CHECK (status NOT IN ('angenommen', 'abgeschlossen', 'storniert') OR angenommen IS NOT NULL),
    CHECK ((status IN ('abgeschlossen', 'zurueckgezogen', 'erloschen', 'storniert')) = (beendet IS NOT NULL)),
    CHECK (status <> 'abgeschlossen' OR offen_cent = 0)
);
CREATE INDEX bestellung_kunde ON auftrag.bestellung (kundennummer, datum);
CREATE INDEX bestellung_frist ON auftrag.bestellung (erlischt_am) WHERE erlischt_am IS NOT NULL;
COMMENT ON TABLE auftrag.bestellung IS 'Datenklasse A; Frist: 7 Jahre ab Jahresende, OSS 10 Jahre';

-- Unveränderliche Auftragsposition mit dem Preis vom Bestellbutton (O-93).
CREATE TABLE auftrag.position (
    bestellung          text NOT NULL REFERENCES auftrag.bestellung (nummer),
    nr                  smallint NOT NULL CHECK (nr >= 1),
    artikelnummer       text NOT NULL REFERENCES katalog.artikel (artikelnummer),
    bezeichnung         text NOT NULL,
    menge               integer NOT NULL CHECK (menge > 0),
    preis_version       bigint NOT NULL,
    listen_netto_cent   bigint NOT NULL,
    einzel_netto_cent   bigint NOT NULL CHECK (einzel_netto_cent > 0),
    netto_cent          bigint NOT NULL CHECK (netto_cent = einzel_netto_cent * menge),
    ust_bp              integer NOT NULL CHECK (ust_bp >= 0),
    gestehung_e4        bigint NOT NULL,
    -- aus eigenem Bestand reserviert und noch zu beschaffen (A-13)
    eigen               integer NOT NULL CHECK (eigen >= 0),
    zu_beschaffen       integer NOT NULL CHECK (zu_beschaffen >= 0),
    PRIMARY KEY (bestellung, nr),
    UNIQUE (bestellung, artikelnummer),
    CHECK (eigen + zu_beschaffen IN (0, menge))
);
COMMENT ON TABLE auftrag.position IS 'Datenklasse A; Frist: wie auftrag.bestellung';

-- Personenbezug der Bestellung, getrennt löschbar (Kap. 51). Beim Löschantrag
-- wandert er in kunde_gesperrt.zuordnung.
CREATE TABLE auftrag.angaben (
    bestellung        text PRIMARY KEY REFERENCES auftrag.bestellung (nummer),
    rechnungsadresse  jsonb NOT NULL,
    lieferadresse     jsonb NOT NULL,
    bestellreferenz   text NOT NULL DEFAULT '' CHECK (length(bestellreferenz) <= 80),
    kostenstelle      text NOT NULL DEFAULT '' CHECK (length(kostenstelle) <= 80)
);
COMMENT ON TABLE auftrag.angaben IS 'Datenklasse A; Frist: wie auftrag.bestellung, nach Löschantrag in kunde_gesperrt';

-- Je Bestellung höchstens eine Entscheidung der Firma und eine von PPC;
-- die erste gilt (SV-05).
CREATE TABLE auftrag.freigabe (
    bestellung  text NOT NULL REFERENCES auftrag.bestellung (nummer),
    art         text NOT NULL CHECK (art IN ('firma', 'ppc')),
    erteilt     boolean NOT NULL,
    wer_art     text NOT NULL CHECK (wer_art IN ('entscheider', 'kunden_admin', 'ppc_admin')),
    -- Benutzer-UUID des Kunden oder Name des PPC-Admins
    wer         text NOT NULL CHECK (length(wer) BETWEEN 1 AND 120),
    zeitpunkt   timestamptz NOT NULL,
    event_id    uuid NOT NULL UNIQUE,
    PRIMARY KEY (bestellung, art),
    CHECK (art = 'firma' OR wer_art = 'ppc_admin')
);
COMMENT ON TABLE auftrag.freigabe IS 'Datenklasse A; Frist: wie auftrag.bestellung';

CREATE TRIGGER kein_delete BEFORE DELETE ON auftrag.bestellung
    FOR EACH ROW EXECUTE FUNCTION schutz.unveraenderlich();
CREATE TRIGGER kein_update BEFORE UPDATE OR DELETE ON auftrag.position
    FOR EACH ROW EXECUTE FUNCTION schutz.unveraenderlich();
CREATE TRIGGER kein_update BEFORE UPDATE OR DELETE ON auftrag.freigabe
    FOR EACH ROW EXECUTE FUNCTION schutz.unveraenderlich();
CREATE TRIGGER kein_update BEFORE UPDATE OR DELETE ON kunde.loeschregister
    FOR EACH ROW EXECUTE FUNCTION schutz.unveraenderlich();

DO $$
DECLARE t text;
BEGIN
  FOREACH t IN ARRAY ARRAY['kunde.konto', 'kunde.benutzer', 'kunde.adresse', 'kunde.loeschregister',
      'kunde_gesperrt.zuordnung', 'preis.kundenkondition', 'auftrag.bestellung', 'auftrag.position',
      'auftrag.angaben', 'auftrag.freigabe'] LOOP
    EXECUTE format('ALTER TABLE %s OWNER TO ppc_migrate', t);
    EXECUTE format('REVOKE ALL ON %s FROM PUBLIC', t);
  END LOOP;
END $$;

-- Rechte. DELETE nur für löschbare Personendaten; bei Bestellungen ändert
-- ppc_core nur den Verlauf, nie Preise, Mengen oder Kassenstand.
GRANT USAGE ON SCHEMA kunde, kunde_gesperrt, auftrag TO ppc_core;
GRANT SELECT, INSERT, UPDATE, DELETE ON kunde.konto, kunde.benutzer, kunde.adresse, preis.kundenkondition TO ppc_core;
GRANT SELECT, INSERT ON kunde.loeschregister TO ppc_core;
GRANT INSERT, DELETE, SELECT (kundennummer, frist_bis) ON kunde_gesperrt.zuordnung TO ppc_core;
GRANT SELECT, INSERT, UPDATE (status, offen_cent, erlischt_am, angenommen, beendet) ON auftrag.bestellung TO ppc_core;
GRANT SELECT, INSERT ON auftrag.position, auftrag.freigabe TO ppc_core;
GRANT SELECT, INSERT, DELETE ON auftrag.angaben TO ppc_core;
