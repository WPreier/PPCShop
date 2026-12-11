-- 0010 Admin-Zugang: Konten, Passkeys, Sitzungen, Challenges, Vorgänge der
-- Stufe 4 (ShopPlan Kap. 13 Sicherheit, Kap. 41 Abschnitt 4 / O-82, Kap. 48
-- §2.3 IT-Ticket je Admin-Aktion, O-30 nur Büronetz).
--
-- Nummer 0010 ist für AP-3 fest reserviert (0009 = Belege, AP-2). Die
-- Migration hängt nur von 0001 bis 0003 ab und läuft auch vor 0009.
--
-- Rollen: ppc_core (der Dienst ppc-admin meldet sich als ppc_core an) liest
-- und schreibt; ppc_verify liest die Protokolle, aber nie Sitzungs- oder
-- Einrichtungs-Hashes. Geheimnisse liegen nur als SHA-256 vor.
-- Nichts wird gelöscht: Sitzungen enden mit beendet_am, Passkeys mit
-- widerrufen_am, Vorgänge mit einem Status.

-- Neuer Passkey (nach Erstzugang oder ausgeführtem Vorgang der Stufe 4).
INSERT INTO journal.typ (name, schema_version_max, nur_information) VALUES
    ('ADMIN_PASSKEY_REGISTRIERT', 1, true);

-- --------------------------------------------------- Journal admin_aktion
-- Erstzugang über die Server-Konsole (ppc-admin einrichten): Es gibt noch
-- keinen Passkey, also auch keine Transaktionsbestätigung. Zulässig nur für
-- die Aktion admin.einrichten (Auslegung A-ADM-01, docs/admin-api.md).
ALTER TABLE journal.admin_aktion DROP CONSTRAINT admin_aktion_bestaetigung_check;
ALTER TABLE journal.admin_aktion DROP CONSTRAINT admin_aktion_check1;
ALTER TABLE journal.admin_aktion
    ADD CONSTRAINT admin_aktion_bestaetigung_check CHECK (bestaetigung IN
        ('keine', 'passkey', 'freigabesitzung', 'transaktionsbestaetigung', 'server_konsole')),
    ADD CONSTRAINT admin_aktion_stufe4_check CHECK (stufe <> 4 OR bestaetigung IN
        ('transaktionsbestaetigung', 'server_konsole')),
    ADD CONSTRAINT admin_aktion_konsole_check CHECK (bestaetigung <> 'server_konsole'
        OR (aktion = 'admin.einrichten' AND stufe = 4));

-- ------------------------------------------------------------- Schema
CREATE SCHEMA admin AUTHORIZATION ppc_migrate;
GRANT USAGE ON SCHEMA admin TO ppc_core, ppc_verify;

-- Admin-Konten. hoechste_stufe begrenzt, was das Konto überhaupt darf
-- (Rollen für spätere Mitarbeiter, Kap. 13 Punkt 5). benutzer_handle ist die
-- WebAuthn-User-ID (Zufall, keine Personendaten).
CREATE TABLE admin.konto (
    id              text        PRIMARY KEY CHECK (id ~ '^[a-z][a-z0-9._-]{1,39}$'),
    name            text        NOT NULL CHECK (length(name) BETWEEN 1 AND 200),
    benutzer_handle bytea       NOT NULL UNIQUE CHECK (length(benutzer_handle) = 16),
    hoechste_stufe  smallint    NOT NULL CHECK (hoechste_stufe BETWEEN 1 AND 4),
    gesperrt        boolean     NOT NULL DEFAULT false,
    angelegt        timestamptz NOT NULL,
    geaendert       timestamptz NOT NULL
);

-- Passkeys. hardware = nicht synchronisierbar (Flag BE = 0 bei der
-- Registrierung); nur solche Schlüssel bestätigen Stufe 4.
CREATE TABLE admin.passkey (
    credential_id   bytea       PRIMARY KEY CHECK (length(credential_id) BETWEEN 16 AND 1023),
    konto_id        text        NOT NULL REFERENCES admin.konto (id),
    alg             integer     NOT NULL CHECK (alg IN (-7, -8, -257)),
    oeffentlich     bytea       NOT NULL CHECK (length(oeffentlich) BETWEEN 32 AND 1100),
    zaehler         bigint      NOT NULL CHECK (zaehler BETWEEN 0 AND 4294967295),
    hardware        boolean     NOT NULL,
    aaguid          uuid        NOT NULL,
    attestierung    text        NOT NULL CHECK (attestierung ~ '^[a-z0-9-]{1,32}$'),
    bezeichnung     text        NOT NULL CHECK (length(bezeichnung) BETWEEN 1 AND 100),
    angelegt        timestamptz NOT NULL,
    zuletzt_benutzt timestamptz,
    widerrufen_am   timestamptz
);
CREATE INDEX passkey_konto ON admin.passkey (konto_id) WHERE widerrufen_am IS NULL;

-- Einmalige Einrichtungscodes für die Registrierung eines Passkeys
-- (Erstzugang über die Konsole oder ausgeführter Vorgang der Stufe 4).
CREATE TABLE admin.einrichtung (
    code_sha256   bytea       PRIMARY KEY CHECK (length(code_sha256) = 32),
    konto_id      text        NOT NULL REFERENCES admin.konto (id),
    hardware_noetig boolean   NOT NULL DEFAULT false,
    angelegt      timestamptz NOT NULL,
    ablauf        timestamptz NOT NULL,
    verbraucht_am timestamptz,
    CHECK (ablauf > angelegt)
);

-- Sitzungen. Das Token kennt nur der Client; gespeichert ist sein SHA-256.
-- freigabe_bis: Stufe 3/4 freigeschaltet (höchstens 15 min, Kap. 41 §4).
CREATE TABLE admin.sitzung (
    id             uuid        PRIMARY KEY,
    token_sha256   bytea       NOT NULL UNIQUE CHECK (length(token_sha256) = 32),
    konto_id       text        NOT NULL REFERENCES admin.konto (id),
    credential_id  bytea       NOT NULL REFERENCES admin.passkey (credential_id),
    adresse        inet        NOT NULL,
    angelegt       timestamptz NOT NULL,
    zuletzt_aktiv  timestamptz NOT NULL,
    ablauf_absolut timestamptz NOT NULL,
    freigabe_bis   timestamptz,
    beendet_am     timestamptz,
    beendet_grund  text CHECK (beendet_grund IN ('abmeldung', 'leerlauf', 'ablauf', 'sperre', 'widerruf'))
);
CREATE INDEX sitzung_konto ON admin.sitzung (konto_id) WHERE beendet_am IS NULL;

-- WebAuthn-Challenges, je genau einmal verwendbar. bindung = SHA-256 über das,
-- was bestätigt wird (Aktion und Inhalt bei Stufe 3, Vorgang bei Stufe 4).
CREATE TABLE admin.challenge (
    id            uuid        PRIMARY KEY,
    zweck         text        NOT NULL CHECK (zweck IN
                    ('registrierung', 'anmeldung', 'freigabesitzung', 'aktion', 'vorgang')),
    challenge     bytea       NOT NULL CHECK (length(challenge) = 32),
    konto_id      text        REFERENCES admin.konto (id),
    sitzung_id    uuid        REFERENCES admin.sitzung (id),
    bindung       bytea       CHECK (length(bindung) = 32),
    einrichtung   bytea       REFERENCES admin.einrichtung (code_sha256),
    angelegt      timestamptz NOT NULL,
    ablauf        timestamptz NOT NULL,
    verbraucht_am timestamptz,
    -- Stufe 3 einzeln: nach erfolgreicher Prüfung einmal für genau diese Aktion einlösbar.
    bestaetigt_am timestamptz,
    eingeloest_am timestamptz
);
CREATE INDEX challenge_ablauf ON admin.challenge (ablauf) WHERE verbraucht_am IS NULL;

-- Vorgänge der Stufe 4: Der Server legt den Inhalt unveränderbar fest
-- (inhalt_kanon, Hash-Vertrag v1 kanonisch), die Bestätigung am zweiten Gerät
-- gilt nur für diesen Hash, ausgeführt wird frühestens 24 h danach.
CREATE TABLE admin.vorgang (
    id             uuid        PRIMARY KEY,
    konto_id       text        NOT NULL REFERENCES admin.konto (id),
    aktion         text        NOT NULL CHECK (aktion ~ '^[a-z][a-z0-9_.]{1,79}$'),
    inhalt_kanon   bytea       NOT NULL CHECK (length(inhalt_kanon) BETWEEN 2 AND 16384),
    inhalt_sha256  bytea       NOT NULL CHECK (length(inhalt_sha256) = 32),
    grund          text        NOT NULL CHECK (length(grund) BETWEEN 1 AND 2000),
    it_ticket_id   text        CHECK (it_ticket_id ~ '^[A-Za-z0-9._-]{1,64}$'),
    anzeige_sha256 bytea       NOT NULL CHECK (length(anzeige_sha256) = 32),  -- Link fürs zweite Gerät
    status         text        NOT NULL DEFAULT 'offen' CHECK (status IN
                     ('offen', 'bestaetigt', 'ausgefuehrt', 'abgebrochen', 'abgelaufen')),
    angelegt       timestamptz NOT NULL,
    bestaetigen_bis timestamptz NOT NULL,
    bestaetigt_am  timestamptz,
    bestaetigt_mit bytea       REFERENCES admin.passkey (credential_id),
    ausfuehrbar_ab timestamptz,
    ausfuehrbar_bis timestamptz,
    erledigt_am    timestamptz,
    erledigt_von   text,
    event_id       uuid,       -- ADMIN_AKTION der Ausführung
    CHECK (status NOT IN ('bestaetigt', 'ausgefuehrt') OR
           (bestaetigt_am IS NOT NULL AND bestaetigt_mit IS NOT NULL
            AND ausfuehrbar_ab >= bestaetigt_am + interval '24 hours')),
    CHECK (status <> 'ausgefuehrt' OR (event_id IS NOT NULL AND erledigt_am >= ausfuehrbar_ab))
);
CREATE INDEX vorgang_offen ON admin.vorgang (konto_id) WHERE status IN ('offen', 'bestaetigt');

-- Mitteilung an die zweite Adresse bei Stufe 4 (Kap. 41 §4). Versand mit
-- M-Con kommt später; bis dahin steht die Mitteilung hier und auf der Seite
-- offene Punkte.
CREATE TABLE admin.mitteilung (
    id         uuid        PRIMARY KEY,
    vorgang_id uuid        NOT NULL REFERENCES admin.vorgang (id),
    art        text        NOT NULL CHECK (art IN ('vorgang_bestaetigt', 'vorgang_ausgefuehrt')),
    angelegt   timestamptz NOT NULL,
    versendet_am timestamptz
);

-- Anmeldeprotokoll: Erfolg und Ablehnung (Sperre nach Fehlversuchen).
CREATE TABLE admin.anmeldung (
    id       bigint      GENERATED ALWAYS AS IDENTITY PRIMARY KEY,
    zeit     timestamptz NOT NULL,
    konto_id text,
    adresse  inet        NOT NULL,
    ergebnis text        NOT NULL CHECK (ergebnis IN ('erfolg', 'abgelehnt')),
    grund    text        NOT NULL CHECK (length(grund) BETWEEN 1 AND 200)
);
CREATE INDEX anmeldung_konto ON admin.anmeldung (konto_id, zeit);
CREATE TRIGGER kein_update BEFORE UPDATE OR DELETE ON admin.anmeldung
  FOR EACH ROW EXECUTE FUNCTION schutz.unveraenderlich();
CREATE TRIGGER kein_truncate BEFORE TRUNCATE ON admin.anmeldung
  FOR EACH STATEMENT EXECUTE FUNCTION schutz.unveraenderlich();

-- Kein Löschen von Konten, Passkeys, Sitzungen und Vorgängen.
CREATE TRIGGER kein_delete BEFORE DELETE ON admin.konto
  FOR EACH ROW EXECUTE FUNCTION schutz.unveraenderlich();
CREATE TRIGGER kein_delete BEFORE DELETE ON admin.passkey
  FOR EACH ROW EXECUTE FUNCTION schutz.unveraenderlich();
CREATE TRIGGER kein_delete BEFORE DELETE ON admin.vorgang
  FOR EACH ROW EXECUTE FUNCTION schutz.unveraenderlich();

ALTER TABLE admin.konto OWNER TO ppc_migrate;
ALTER TABLE admin.passkey OWNER TO ppc_migrate;
ALTER TABLE admin.einrichtung OWNER TO ppc_migrate;
ALTER TABLE admin.sitzung OWNER TO ppc_migrate;
ALTER TABLE admin.challenge OWNER TO ppc_migrate;
ALTER TABLE admin.vorgang OWNER TO ppc_migrate;
ALTER TABLE admin.mitteilung OWNER TO ppc_migrate;
ALTER TABLE admin.anmeldung OWNER TO ppc_migrate;
REVOKE ALL ON ALL TABLES IN SCHEMA admin FROM PUBLIC;

GRANT SELECT, INSERT, UPDATE ON admin.konto, admin.passkey, admin.einrichtung,
    admin.sitzung, admin.challenge, admin.vorgang, admin.mitteilung TO ppc_core;
GRANT SELECT, INSERT ON admin.anmeldung TO ppc_core;
-- ppc_verify: Konten, Schlüssel (öffentlich), Vorgänge und Protokoll; keine Token-Hashes.
GRANT SELECT ON admin.konto, admin.passkey, admin.vorgang, admin.anmeldung TO ppc_verify;
