-- 0001 Journal: Rollen, Schemas, Typenverzeichnis, Ereignistabelle,
-- Hash-Vertrag v1 in SQL, geschützte Funktion journal.buchen(), Schutz-Trigger.
-- ShopPlan Kap. 06 (Ebene 1 und 2, O-79) und Kap. 40 (Hash-Vertrag).
--
-- Der Migrationslauf (ppc-db) setzt vorher SET LOCAL ppc.migration = 'aktiv'
-- und schreibt die Migration ins Protokoll migration.protokoll.
-- Erweitern, dann aufräumen (Kap. 36): Diese Datei wird nach der Auslieferung
-- nie mehr geändert; Änderungen kommen als neue Migration.

-- Rollen gelten für den ganzen Cluster; nur anlegen, wenn sie fehlen.
DO $$
DECLARE r text;
BEGIN
  FOREACH r IN ARRAY ARRAY['ppc_migrate', 'ppc_ledger', 'ppc_core', 'ppc_verify'] LOOP
    IF NOT EXISTS (SELECT 1 FROM pg_roles WHERE rolname = r) THEN
      BEGIN
        IF r = 'ppc_migrate' THEN
          EXECUTE format('CREATE ROLE %I NOLOGIN', r);   -- Eigentümer, im Alltag gesperrt
        ELSE
          EXECUTE format('CREATE ROLE %I LOGIN', r);
        END IF;
      EXCEPTION WHEN duplicate_object OR unique_violation THEN
        NULL;  -- gleichzeitig von einer anderen Datenbank im Cluster angelegt
      END;
    END IF;
  END LOOP;
END $$;

CREATE SCHEMA journal AUTHORIZATION ppc_migrate;
CREATE SCHEMA schutz  AUTHORIZATION ppc_migrate;   -- Schutzfunktionen getrennt vom Journal
REVOKE ALL ON SCHEMA journal, schutz FROM PUBLIC;
GRANT USAGE ON SCHEMA journal TO ppc_ledger, ppc_core, ppc_verify;

-- Typenverzeichnis (Kap. 06 "Ereignistypen", Kap. 40 "Rückfall und unbekannte Ereignisse").
-- nur_information = true: eine ältere Programmversion darf den Typ überspringen.
-- Alle Typen, die Bestände, Forderungen oder Guthaben ändern, stehen auf false.
CREATE TABLE journal.typ (
    name               text     PRIMARY KEY CHECK (name ~ '^[A-Z][A-Z0-9_]{2,63}$'),
    schema_version_max smallint NOT NULL CHECK (schema_version_max >= 1),
    nur_information    boolean  NOT NULL
);
ALTER TABLE journal.typ OWNER TO ppc_migrate;
REVOKE ALL ON journal.typ FROM PUBLIC;
GRANT SELECT ON journal.typ TO ppc_ledger, ppc_core, ppc_verify;

INSERT INTO journal.typ (name, schema_version_max, nur_information) VALUES
    ('ABGESTELLT', 1, false),
    ('ABHOLUNG_DURCH_KUNDE', 1, false),
    ('ABWERTUNG', 1, false),
    ('ADMIN_AKTION', 1, false),
    ('AKTIONSCODE_ANGELEGT', 1, false),
    ('ANGEBOT_ABGELAUFEN', 1, false),
    ('ANGEBOT_ANGEFRAGT', 1, true),
    ('ANGEBOT_ANGENOMMEN', 1, false),
    ('ANGEBOT_ERSTELLT', 1, false),
    ('ANLAGE_ABGANG', 1, false),
    ('ANLAGE_ZUGANG', 1, false),
    ('AUFGABE_ABGESCHLOSSEN', 1, true),
    ('AUFGABE_ANGELEGT', 1, true),
    ('AUFTRAGSZEILE_NICHT_LIEFERBAR', 1, false),
    ('AUFTRAG_ANGENOMMEN', 1, false),
    ('BELEG_ERFASST', 1, false),
    ('BERICHT_ERSTELLT', 1, true),
    ('BESTAND_KORRIGIERT', 1, false),
    ('BESTELLFREIGABE_ABGELEHNT', 1, false),
    ('BESTELLFREIGABE_ANGEFORDERT', 1, true),
    ('BESTELLFREIGABE_ERTEILT', 1, false),
    ('BESTELLUNG_ABGELEHNT', 1, false),
    ('BESTELLUNG_EINGEGANGEN', 1, false),
    ('BESTELLUNG_ERLOSCHEN', 1, false),
    ('BESTELLUNG_STORNIERT', 1, false),
    ('BESTELLUNG_ZURUECKGEZOGEN', 1, false),
    ('BEWERTUNG_ABGEGEBEN', 1, true),
    ('BEWERTUNG_ENTFERNT', 1, true),
    ('BUERF_QUITTUNG', 1, true),
    ('DATENLOESCHUNG', 1, false),
    ('EINGANGSKONTROLLE', 1, false),
    ('EINGANGSRECHNUNG_EMPFANGEN', 1, false),
    ('EINWILLIGUNG_ERTEILT', 1, true),
    ('EINWILLIGUNG_WIDERRUFEN', 1, true),
    ('ENTSORGUNG', 1, false),
    ('ERECHNUNG_ABGELEHNT', 1, false),
    ('ERECHNUNG_UEBERMITTELT', 1, true),
    ('ERECHNUNG_ZUGESTELLT', 1, true),
    ('ERSTATTUNGSWEG_VEREINBART', 1, false),
    ('ERSTATTUNG_AUSGEFUEHRT', 1, false),
    ('EXPORT_BUERF', 1, true),
    ('FIRMENFREIGABE_ABGELEHNT', 1, false),
    ('FIRMENFREIGABE_ANGEFORDERT', 1, true),
    ('FIRMENFREIGABE_ERTEILT', 1, false),
    ('FORDERUNG_ABGESCHRIEBEN', 1, false),
    ('FREIGABERECHT_GEAENDERT', 1, false),
    ('GERAET_AUSGEMUSTERT', 1, false),
    ('GERAET_ERFASST_DURCH_KUNDE', 1, false),
    ('GERAET_GEAENDERT', 1, false),
    ('GUTHABEN_AUSZAHLUNG', 1, false),
    ('GUTHABEN_VERWENDUNG', 1, false),
    ('GUTHABEN_ZUGANG', 1, false),
    ('GUTSCHEIN_AUSGEGEBEN', 1, false),
    ('GUTSCHEIN_EINGELOEST', 1, false),
    ('GUTSCHRIFT_ERSTELLT', 1, false),
    ('INVENTUR', 1, false),
    ('INVENTUR_DIFFERENZ', 1, false),
    ('KONTO_BESTAETIGT', 1, false),
    ('KONTO_BESTAETIGUNG_ENTZOGEN', 1, false),
    ('KORREKTUR', 1, false),
    ('KOSTEN_ZUGEORDNET', 1, false),
    ('KUENDIGUNG_ZURUECKGENOMMEN', 1, false),
    ('KUNDENREGEL_GEAENDERT', 1, false),
    ('KUNDE_ANGELEGT', 1, false),
    ('KUNDE_ENTSPERRT', 1, false),
    ('KUNDE_GELOESCHT', 1, false),
    ('KUNDE_GESPERRT', 1, false),
    ('LAGERREGEL_GEAENDERT', 1, false),
    ('LASTSCHRIFT_EINGEREICHT', 1, false),
    ('LEISTUNG_ENTSPERRT', 1, false),
    ('LEISTUNG_GESPERRT', 1, false),
    ('LIEFERANTENBESTELLUNG_ABGELEHNT', 1, false),
    ('LIEFERANTENGUTSCHRIFT', 1, false),
    ('LIEFERANTENKATEGORIE_GEAENDERT', 1, true),
    ('LIEFERANT_GEWECHSELT', 1, false),
    ('MAHNUNG_ERSTELLT', 1, false),
    ('MAIL_ZUGESTELLT', 1, true),
    ('MANDAT_ERTEILT', 1, false),
    ('MANDAT_WIDERRUFEN', 1, false),
    ('NACHBESTELL_CODE_ERSTELLT', 1, false),
    ('NACHBESTELL_CODE_GESPERRT', 1, false),
    ('OSS_MELDEDATEN_ERSTELLT', 1, false),
    ('OSS_SCHWELLE_ERREICHT', 1, false),
    ('PAKET_VERSANDT', 1, false),
    ('PAKET_ZUGESTELLT', 1, false),
    ('PAKET_ZURUECKGEGEBEN', 1, false),
    ('PREIS_VEROEFFENTLICHT', 1, false),
    ('RECHNUNG_ERSTELLT', 1, false),
    ('RELEASE_INSTALLIERT', 1, true),
    ('RELEASE_ZURUECKGENOMMEN', 1, true),
    ('RUECKBUCHUNG_KARTE', 1, false),
    ('RUECKLASTSCHRIFT', 1, false),
    ('RUECKNAHME', 1, false),
    ('RUECKSENDUNG_LIEFERANT', 1, false),
    ('RUECKTRITT_ERKLAERT', 1, false),
    ('SCHADEN_ENTSCHEIDUNG', 1, false),
    ('SIEGEL', 1, true),
    ('SIEGEL_VEROEFFENTLICHT', 1, true),
    ('STORNO', 1, false),
    ('STORNO_ANGEFRAGT', 1, true),
    ('UEBERGABE', 1, false),
    ('UMLAGERUNG', 1, false),
    ('UMLAGERUNG_EINGANG', 1, false),
    ('UMLAGERUNG_START', 1, false),
    ('VERKAUF', 1, false),
    ('VERTRAG_BEENDET', 1, false),
    ('VERTRAG_BEGONNEN', 1, false),
    ('VERTRAG_GEAENDERT', 1, false),
    ('VERTRAG_GEKUENDIGT', 1, false),
    ('VERTRAG_VERLAENGERT', 1, false),
    ('WARENEINGANG', 1, false),
    ('WARTUNGSVERTRAG_ERFASST', 1, false),
    ('ZAHLUNGSGEBUEHR', 1, false),
    ('ZAHLUNG_ABGELAUFEN', 1, false),
    ('ZAHLUNG_ABGELEHNT', 1, false),
    ('ZAHLUNG_ABWEICHUNG', 1, false),
    ('ZAHLUNG_EINGEGANGEN', 1, false),
    ('ZUSTELLAUFPREIS', 1, false),
    ('ZUSTELLREGEL_GEAENDERT', 1, false),
    ('ZUSTELLUNG_STORNIERT', 1, false);

CREATE TABLE journal.ereignis (
    seq            bigint      PRIMARY KEY CHECK (seq >= 1),
    event_id       uuid        NOT NULL UNIQUE,      -- zugleich Antrags-UUID (Idempotenz)
    recorded_at    timestamptz NOT NULL,
    business_date  date        NOT NULL,
    device_time    timestamptz,
    event_type     text        NOT NULL REFERENCES journal.typ (name),
    schema_version smallint    NOT NULL CHECK (schema_version >= 1),
    actor          text        NOT NULL,
    device_id      text,
    vorgang_id     uuid,
    geschaefts_ref text        NOT NULL DEFAULT '',
    lot_id         text,
    unit_id        text,
    payload        jsonb       NOT NULL,
    payload_kanon  bytea       NOT NULL,             -- exakt die gehashten Bytes (RFC 8785)
    refs_event_id  uuid        REFERENCES journal.ereignis (event_id),
    doc_sha256     bytea[],
    prev_hash      bytea       NOT NULL CHECK (length(prev_hash) = 32),
    hash           bytea       NOT NULL CHECK (length(hash) = 32)
);
ALTER TABLE journal.ereignis OWNER TO ppc_migrate;
REVOKE ALL ON journal.ereignis FROM PUBLIC;
GRANT INSERT, SELECT ON journal.ereignis TO ppc_ledger;
GRANT SELECT ON journal.ereignis TO ppc_core, ppc_verify;

-- Hash-Vertrag Ereignis-Version 1 (Kap. 40). Muss journal/vektoren-v1.json bestehen.
CREATE FUNCTION journal.hash_v1(
    p_seq bigint, p_event_id uuid, p_prev_hash bytea, p_typ text,
    p_schema_version smallint, p_zeitpunkt_us bigint, p_geschaefts_ref text,
    p_payload_kanon bytea
) RETURNS bytea
LANGUAGE plpgsql IMMUTABLE STRICT
SET search_path = pg_catalog, pg_temp
AS $$
DECLARE
  v_typ bytea := convert_to(p_typ, 'UTF8');
  v_ref bytea := convert_to(p_geschaefts_ref, 'UTF8');
BEGIN
  IF p_seq < 1 THEN RAISE EXCEPTION 'seq beginnt bei 1'; END IF;
  IF length(p_prev_hash) <> 32 THEN RAISE EXCEPTION 'prev_hash muss 32 Bytes haben'; END IF;
  IF length(v_typ) = 0 OR length(v_typ) > 65535 THEN RAISE EXCEPTION 'Ereignistyp leer oder zu lang'; END IF;
  IF length(v_ref) > 65535 THEN RAISE EXCEPTION 'Geschäftsreferenz zu lang'; END IF;
  IF p_schema_version < 1 THEN RAISE EXCEPTION 'schema_version beginnt bei 1'; END IF;
  RETURN sha256(
       '\x5050432d4a4f55524e414c0001'::bytea                -- "PPC-JOURNAL" 0x00 0x01
    || int8send(p_seq)
    || uuid_send(p_event_id)
    || p_prev_hash
    || substring(int4send(length(v_typ)) FROM 3 FOR 2) || v_typ
    || substring(int4send(p_schema_version::int) FROM 3 FOR 2)
    || int8send(p_zeitpunkt_us)
    || substring(int4send(length(v_ref)) FROM 3 FOR 2) || v_ref
    || int4send(length(p_payload_kanon)) || p_payload_kanon);
END $$;
ALTER FUNCTION journal.hash_v1(bigint, uuid, bytea, text, smallint, bigint, text, bytea) OWNER TO ppc_migrate;
REVOKE ALL ON FUNCTION journal.hash_v1(bigint, uuid, bytea, text, smallint, bigint, text, bytea) FROM PUBLIC;
GRANT EXECUTE ON FUNCTION journal.hash_v1(bigint, uuid, bytea, text, smallint, bigint, text, bytea)
  TO ppc_ledger, ppc_core, ppc_verify;

-- Geschützte Schreibfunktion (O-79): läuft in der Transaktion des Geschäftsvorgangs.
-- Scheitert das Journal, scheitert der ganze Vorgang.
CREATE FUNCTION journal.buchen(
    p_event_id       uuid,
    p_typ            text,
    p_schema_version smallint,
    p_business_date  date,
    p_actor          text,
    p_payload_kanon  bytea,
    p_geschaefts_ref text        DEFAULT '',
    p_vorgang_id     uuid        DEFAULT NULL,
    p_device_id      text        DEFAULT NULL,
    p_device_time    timestamptz DEFAULT NULL,
    p_lot_id         text        DEFAULT NULL,
    p_unit_id        text        DEFAULT NULL,
    p_refs_event_id  uuid        DEFAULT NULL,
    p_doc_sha256     bytea[]     DEFAULT NULL
) RETURNS TABLE (ergebnis_seq bigint, ergebnis_hash bytea, neu boolean)
LANGUAGE plpgsql VOLATILE SECURITY DEFINER
SET search_path = pg_catalog, pg_temp
AS $$
DECLARE
  v_alt     journal.ereignis%ROWTYPE;
  v_typ     journal.typ%ROWTYPE;
  v_payload jsonb;
  v_seq     bigint;
  v_prev    bytea;
  v_zeit    timestamptz;
  v_us      bigint;
  v_hash    bytea;
  v_ref     text := coalesce(p_geschaefts_ref, '');
BEGIN
  -- Eine Sperre für das ganze Journal: lückenlose seq, keine Verzweigung.
  -- Schlüssel = 'PPCJ' als Ganzzahl.
  PERFORM pg_advisory_xact_lock(1347437386);

  -- Idempotenz über die Antrags-UUID.
  SELECT * INTO v_alt FROM journal.ereignis e WHERE e.event_id = p_event_id;
  IF FOUND THEN
    IF v_alt.event_type IS DISTINCT FROM p_typ
       OR v_alt.payload_kanon IS DISTINCT FROM p_payload_kanon
       OR v_alt.geschaefts_ref IS DISTINCT FROM v_ref THEN
      RAISE EXCEPTION 'Antrag % ist bereits mit anderem Inhalt gebucht (seq %)', p_event_id, v_alt.seq
        USING ERRCODE = 'unique_violation';
    END IF;
    RETURN QUERY SELECT v_alt.seq, v_alt.hash, false;
    RETURN;
  END IF;

  SELECT * INTO v_typ FROM journal.typ t WHERE t.name = p_typ;
  IF NOT FOUND THEN
    RAISE EXCEPTION 'unbekannter Ereignistyp %', p_typ USING ERRCODE = 'check_violation';
  END IF;
  IF p_schema_version IS NULL OR p_schema_version < 1 OR p_schema_version > v_typ.schema_version_max THEN
    RAISE EXCEPTION 'Schema-Version % für % nicht zulässig (höchstens %)',
      p_schema_version, p_typ, v_typ.schema_version_max USING ERRCODE = 'check_violation';
  END IF;
  IF p_typ IN ('STORNO', 'KORREKTUR') AND p_refs_event_id IS NULL THEN
    RAISE EXCEPTION '% braucht den Verweis auf das Original', p_typ USING ERRCODE = 'check_violation';
  END IF;
  IF p_actor IS NULL OR p_actor = '' THEN
    RAISE EXCEPTION 'actor fehlt' USING ERRCODE = 'check_violation';
  END IF;

  -- Inhalt: gültiges UTF-8-JSON-Objekt. Die kanonische Form prüft ppc-verify.
  v_payload := convert_from(p_payload_kanon, 'UTF8')::jsonb;
  IF jsonb_typeof(v_payload) <> 'object' THEN
    RAISE EXCEPTION 'Inhalt muss ein JSON-Objekt sein' USING ERRCODE = 'check_violation';
  END IF;

  SELECT e.seq, e.hash INTO v_seq, v_prev FROM journal.ereignis e ORDER BY e.seq DESC LIMIT 1;
  IF NOT FOUND THEN
    v_seq  := 0;
    v_prev := '\x0000000000000000000000000000000000000000000000000000000000000000'::bytea;
  END IF;
  v_seq  := v_seq + 1;
  v_zeit := clock_timestamp();                       -- timestamptz: Auflösung 1 µs
  v_us   := (extract(epoch FROM v_zeit) * 1000000)::bigint;
  v_hash := journal.hash_v1(v_seq, p_event_id, v_prev, p_typ, p_schema_version, v_us, v_ref, p_payload_kanon);

  INSERT INTO journal.ereignis (
    seq, event_id, recorded_at, business_date, device_time, event_type, schema_version,
    actor, device_id, vorgang_id, geschaefts_ref, lot_id, unit_id, payload, payload_kanon,
    refs_event_id, doc_sha256, prev_hash, hash)
  VALUES (
    v_seq, p_event_id, v_zeit, p_business_date, p_device_time, p_typ, p_schema_version,
    p_actor, p_device_id, p_vorgang_id, v_ref, p_lot_id, p_unit_id, v_payload, p_payload_kanon,
    p_refs_event_id, p_doc_sha256, v_prev, v_hash);

  RETURN QUERY SELECT v_seq, v_hash, true;
END $$;
-- Eigentümer ist der einzige Schreiber ppc_ledger (SECURITY DEFINER).
ALTER FUNCTION journal.buchen(uuid, text, smallint, date, text, bytea, text, uuid, text, timestamptz, text, text, uuid, bytea[])
  OWNER TO ppc_ledger;
REVOKE ALL ON FUNCTION journal.buchen(uuid, text, smallint, date, text, bytea, text, uuid, text, timestamptz, text, text, uuid, bytea[])
  FROM PUBLIC;
GRANT EXECUTE ON FUNCTION journal.buchen(uuid, text, smallint, date, text, bytea, text, uuid, text, timestamptz, text, text, uuid, bytea[])
  TO ppc_core;

-- Ebene 1: Zeilen unveränderlich, auch für den Superuser (solange die Trigger aktiv sind).
CREATE FUNCTION schutz.unveraenderlich() RETURNS trigger
LANGUAGE plpgsql
SET search_path = pg_catalog, pg_temp
AS $$
BEGIN
  RAISE EXCEPTION 'Journal ist unveränderlich (% auf %)', TG_OP, TG_TABLE_NAME
    USING ERRCODE = 'insufficient_privilege';
END $$;
ALTER FUNCTION schutz.unveraenderlich() OWNER TO ppc_migrate;

CREATE TRIGGER kein_update BEFORE UPDATE OR DELETE ON journal.ereignis
  FOR EACH ROW EXECUTE FUNCTION schutz.unveraenderlich();
CREATE TRIGGER kein_truncate BEFORE TRUNCATE ON journal.ereignis
  FOR EACH STATEMENT EXECUTE FUNCTION schutz.unveraenderlich();
CREATE TRIGGER kein_update BEFORE UPDATE OR DELETE ON journal.typ
  FOR EACH ROW EXECUTE FUNCTION schutz.unveraenderlich();
CREATE TRIGGER kein_truncate BEFORE TRUNCATE ON journal.typ
  FOR EACH STATEMENT EXECUTE FUNCTION schutz.unveraenderlich();

-- Struktur: DDL in journal und schutz nur während einer protokollierten Migration.
CREATE FUNCTION schutz.ddl_sperre() RETURNS event_trigger
LANGUAGE plpgsql
SET search_path = pg_catalog, pg_temp
AS $$
DECLARE r record;
BEGIN
  FOR r IN SELECT * FROM pg_event_trigger_ddl_commands() LOOP
    IF r.schema_name IN ('journal', 'schutz')
       AND current_setting('ppc.migration', true) IS DISTINCT FROM 'aktiv' THEN
      RAISE EXCEPTION 'DDL auf % nur in protokollierter Migration', r.schema_name
        USING ERRCODE = 'insufficient_privilege';
    END IF;
  END LOOP;
END $$;
ALTER FUNCTION schutz.ddl_sperre() OWNER TO ppc_migrate;

CREATE FUNCTION schutz.drop_sperre() RETURNS event_trigger
LANGUAGE plpgsql
SET search_path = pg_catalog, pg_temp
AS $$
DECLARE r record;
BEGIN
  FOR r IN SELECT * FROM pg_event_trigger_dropped_objects() LOOP
    IF (r.schema_name IN ('journal', 'schutz')
        OR (r.object_type = 'schema' AND r.object_identity IN ('journal', 'schutz')))
       AND current_setting('ppc.migration', true) IS DISTINCT FROM 'aktiv' THEN
      RAISE EXCEPTION 'DROP auf % nur in protokollierter Migration', r.object_identity
        USING ERRCODE = 'insufficient_privilege';
    END IF;
  END LOOP;
END $$;
ALTER FUNCTION schutz.drop_sperre() OWNER TO ppc_migrate;

CREATE EVENT TRIGGER journal_ddl  ON ddl_command_end EXECUTE FUNCTION schutz.ddl_sperre();
CREATE EVENT TRIGGER journal_drop ON sql_drop        EXECUTE FUNCTION schutz.drop_sperre();
