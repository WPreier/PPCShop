-- 0024 Anbindung an das IT-Ticketsystem (ShopPlan Kap. 11 „Ticketschnittstelle“,
-- Kap. 48 §2.3, RF-30).
--
-- aufgabe.punkt.ticket_status bleibt die Warteschlange. Diese Migration ergänzt je
-- Punkt die Tickets mit ihrer Generation: Ein endgültig geschlossenes Ticket wird
-- nicht wieder geöffnet, sondern bekommt ein Folgeticket mit eigener shop_ref.
-- Der Empfang der Rückmeldungen läuft mit der eigenen Rolle ppc_ticket. Sie darf
-- nur Meldungen ablegen und Tickets zur Prüfung vormerken, nichts entscheiden.
DO $$ BEGIN
  IF NOT EXISTS (SELECT FROM pg_roles WHERE rolname = 'ppc_ticket') THEN
    BEGIN
      CREATE ROLE ppc_ticket NOLOGIN;
    EXCEPTION WHEN duplicate_object OR unique_violation THEN NULL;
    END;
  END IF;
END $$;

CREATE TABLE aufgabe.ticket (
    -- Idempotenzschlüssel beim Ticketsystem: Nummer des Punkts, ab dem ersten
    -- Folgeticket mit Zusatz, z. B. OP-2027-000001.2
    shop_ref      text PRIMARY KEY CHECK (shop_ref ~ '^OP-[0-9]{4}-[0-9]{6}(\.[0-9]{1,4})?$'),
    punkt         text NOT NULL REFERENCES aufgabe.punkt (nummer),
    generation    integer NOT NULL CHECK (generation BETWEEN 1 AND 9999),
    -- vor dem ersten Senden gesetzt; ab dann kann es das Ticket drüben geben
    gesendet      timestamptz,
    it_ticket_id  text CHECK (it_ticket_id ~ '^[A-Za-z0-9._-]{1,64}$'),
    link          text CHECK (link ~ '^https?://' AND length(link) <= 500),
    -- zuletzt gelesener Status im Ticketsystem; neu = noch keine Antwort
    status        text NOT NULL DEFAULT 'neu' CHECK (status IN
                  ('neu', 'offen', 'in_arbeit', 'inaktiv', 'abgelaufen', 'erledigt', 'geschlossen')),
    pruefen       boolean NOT NULL DEFAULT false,
    geprueft      timestamptz,
    -- Stand von Frist und Priorität, den das Ticketsystem kennt
    gemeldet_frist       timestamptz,
    gemeldet_prioritaet  text CHECK (gemeldet_prioritaet IN ('normal', 'dringend', 'kritisch')),
    versuche      integer NOT NULL DEFAULT 0 CHECK (versuche >= 0),
    naechster     timestamptz,
    fehler        text CHECK (length(fehler) <= 500),
    angelegt      timestamptz NOT NULL,
    geaendert     timestamptz NOT NULL,
    UNIQUE (punkt, generation),
    CHECK (it_ticket_id IS NULL OR gesendet IS NOT NULL)
);
CREATE INDEX ticket_pruefen ON aufgabe.ticket (naechster) WHERE pruefen;

-- Rückmeldungen aus dem Ticketsystem. Die id bleibt bei Wiederholungen gleich,
-- darum wird jede Meldung genau einmal abgelegt.
CREATE TABLE aufgabe.ticket_meldung (
    id            text PRIMARY KEY CHECK (length(id) BETWEEN 1 AND 128),
    event         text NOT NULL CHECK (length(event) BETWEEN 1 AND 64),
    shop_ref      text NOT NULL CHECK (length(shop_ref) BETWEEN 1 AND 64),
    daten         jsonb NOT NULL CHECK (jsonb_typeof(daten) = 'object'),
    empfangen     timestamptz NOT NULL,
    verarbeitet   timestamptz
);
CREATE INDEX ticket_meldung_ref ON aufgabe.ticket_meldung (shop_ref, empfangen);
CREATE INDEX ticket_meldung_offen ON aufgabe.ticket_meldung (empfangen) WHERE verarbeitet IS NULL;

-- Schutz gegen Wiedereinspielen; Einträge werden nach 24 Stunden gelöscht.
CREATE TABLE aufgabe.ticket_nonce (
    nonce         text PRIMARY KEY CHECK (length(nonce) BETWEEN 16 AND 128),
    gesehen       timestamptz NOT NULL
);

-- Schon eingetragene Tickets übernehmen.
INSERT INTO aufgabe.ticket (shop_ref, punkt, generation, gesendet, it_ticket_id, status, pruefen,
                            gemeldet_frist, gemeldet_prioritaet, angelegt, geaendert)
SELECT nummer, nummer, 1, angelegt, it_ticket_id, 'offen', true, frist, prioritaet, angelegt, geaendert
  FROM aufgabe.punkt
 WHERE it_ticket_id ~ '^[A-Za-z0-9._-]{1,64}$' AND ticket_status IN ('angelegt', 'schliessen');

ALTER TABLE aufgabe.ticket OWNER TO ppc_migrate;
ALTER TABLE aufgabe.ticket_meldung OWNER TO ppc_migrate;
ALTER TABLE aufgabe.ticket_nonce OWNER TO ppc_migrate;
REVOKE ALL ON aufgabe.ticket, aufgabe.ticket_meldung, aufgabe.ticket_nonce FROM PUBLIC;
GRANT SELECT, INSERT, UPDATE ON aufgabe.ticket TO ppc_core;
GRANT SELECT, UPDATE (verarbeitet) ON aufgabe.ticket_meldung TO ppc_core;
GRANT SELECT ON aufgabe.ticket, aufgabe.ticket_meldung TO ppc_verify;
GRANT USAGE ON SCHEMA aufgabe TO ppc_ticket;
GRANT SELECT (shop_ref), UPDATE (pruefen) ON aufgabe.ticket TO ppc_ticket;
GRANT INSERT, SELECT (id) ON aufgabe.ticket_meldung TO ppc_ticket;
GRANT INSERT, SELECT, DELETE ON aufgabe.ticket_nonce TO ppc_ticket;
