-- 0003 Exporte und Admin-Aktionen (ShopPlan Kap. 06 "Dasselbe gilt für journal.export
-- und journal.admin_aktion", Kap. 13/41 Admin-Stufen, Kap. 48 IT-Ticket je Admin-Aktion).
-- Erweitern, dann aufräumen: nur neue Tabellen und Funktionen.
--
-- Beide Tabellen ergänzen ein Journal-Ereignis um strukturierte Felder. Die
-- Zeile wird in derselben Transaktion abgelegt wie das Ereignis; die
-- Ablagefunktion prüft, dass es das Ereignis mit dem passenden Typ gibt.

-- Exporte: BuErf-Pakete an die Steuerberatung, veröffentlichte Siegel, WORM-Ablage.
CREATE TABLE journal.export (
    event_id      uuid        PRIMARY KEY,         -- Ereignis EXPORT_BUERF bzw. SIEGEL_VEROEFFENTLICHT
    art           text        NOT NULL CHECK (art IN ('buerf', 'siegel_repo', 'worm')),
    von_seq       bigint      NOT NULL CHECK (von_seq >= 1),
    bis_seq       bigint      NOT NULL,
    siegel_nr     bigint,                          -- Siegel, das den Bereich abdeckt
    datei_sha256  bytea       NOT NULL CHECK (length(datei_sha256) = 32),
    ziel          text        NOT NULL CHECK (length(ziel) BETWEEN 1 AND 500),  -- z. B. Repository und Commit
    abgelegt_am   timestamptz NOT NULL DEFAULT clock_timestamp(),
    CHECK (bis_seq >= von_seq)
);
ALTER TABLE journal.export OWNER TO ppc_migrate;
REVOKE ALL ON journal.export FROM PUBLIC;
GRANT SELECT ON journal.export TO ppc_ledger, ppc_core, ppc_verify;
CREATE TRIGGER kein_update BEFORE UPDATE OR DELETE ON journal.export
  FOR EACH ROW EXECUTE FUNCTION schutz.unveraenderlich();
CREATE TRIGGER kein_truncate BEFORE TRUNCATE ON journal.export
  FOR EACH STATEMENT EXECUTE FUNCTION schutz.unveraenderlich();

CREATE FUNCTION journal.export_ablegen(
    p_event_id uuid, p_art text, p_von_seq bigint, p_bis_seq bigint,
    p_siegel_nr bigint, p_datei_sha256 bytea, p_ziel text
) RETURNS void
LANGUAGE plpgsql VOLATILE SECURITY DEFINER
SET search_path = pg_catalog, pg_temp
AS $$
DECLARE v_typ text := CASE p_art WHEN 'buerf' THEN 'EXPORT_BUERF'
                                 WHEN 'siegel_repo' THEN 'SIEGEL_VEROEFFENTLICHT'
                                 WHEN 'worm' THEN 'SIEGEL_VEROEFFENTLICHT' END;
BEGIN
  IF NOT EXISTS (SELECT 1 FROM journal.ereignis e WHERE e.event_id = p_event_id AND e.event_type = v_typ) THEN
    RAISE EXCEPTION 'kein Ereignis % vom Typ % für Export %', p_event_id, v_typ, p_art
      USING ERRCODE = 'check_violation';
  END IF;
  IF p_bis_seq > (SELECT max(e.seq) FROM journal.ereignis e) THEN
    RAISE EXCEPTION 'Export reicht über das Journal hinaus' USING ERRCODE = 'check_violation';
  END IF;
  IF p_siegel_nr IS NOT NULL AND NOT EXISTS (
       SELECT 1 FROM journal.siegel s
        WHERE s.nr = p_siegel_nr AND s.von_seq <= p_von_seq AND s.bis_seq >= p_bis_seq) THEN
    RAISE EXCEPTION 'Siegel % deckt seq % bis % nicht ab', p_siegel_nr, p_von_seq, p_bis_seq
      USING ERRCODE = 'check_violation';
  END IF;
  INSERT INTO journal.export (event_id, art, von_seq, bis_seq, siegel_nr, datei_sha256, ziel)
  VALUES (p_event_id, p_art, p_von_seq, p_bis_seq, p_siegel_nr, p_datei_sha256, p_ziel);
END $$;
ALTER FUNCTION journal.export_ablegen(uuid, text, bigint, bigint, bigint, bytea, text) OWNER TO ppc_migrate;
REVOKE ALL ON FUNCTION journal.export_ablegen(uuid, text, bigint, bigint, bigint, bytea, text) FROM PUBLIC;
GRANT EXECUTE ON FUNCTION journal.export_ablegen(uuid, text, bigint, bigint, bigint, bytea, text)
  TO ppc_ledger, ppc_core;

-- Admin-Aktionen (Kap. 41 Abschnitt 4, O-82): Stufe 1 Lesen wird nicht hier
-- protokolliert; Stufe 2 ohne erneute Bestätigung; Stufe 3 mit Passkey oder
-- Freigabesitzung; Stufe 4 mit servergebundener Transaktionsbestätigung.
CREATE TABLE journal.admin_aktion (
    event_id      uuid        PRIMARY KEY,         -- Ereignis ADMIN_AKTION
    admin         text        NOT NULL CHECK (length(admin) BETWEEN 1 AND 100),
    stufe         smallint    NOT NULL CHECK (stufe BETWEEN 2 AND 4),
    aktion        text        NOT NULL CHECK (aktion ~ '^[a-z][a-z0-9_.]{1,79}$'),
    grund         text        NOT NULL CHECK (length(grund) BETWEEN 1 AND 2000),
    bestaetigung  text        NOT NULL CHECK (bestaetigung IN
                    ('keine', 'passkey', 'freigabesitzung', 'transaktionsbestaetigung')),
    it_ticket_id  text        CHECK (it_ticket_id ~ '^[A-Za-z0-9._-]{1,64}$'),   -- Kap. 48
    abgelegt_am   timestamptz NOT NULL DEFAULT clock_timestamp(),
    CHECK (stufe <> 3 OR bestaetigung IN ('passkey', 'freigabesitzung')),
    CHECK (stufe <> 4 OR bestaetigung = 'transaktionsbestaetigung')
);
ALTER TABLE journal.admin_aktion OWNER TO ppc_migrate;
REVOKE ALL ON journal.admin_aktion FROM PUBLIC;
GRANT SELECT ON journal.admin_aktion TO ppc_ledger, ppc_core, ppc_verify;
CREATE TRIGGER kein_update BEFORE UPDATE OR DELETE ON journal.admin_aktion
  FOR EACH ROW EXECUTE FUNCTION schutz.unveraenderlich();
CREATE TRIGGER kein_truncate BEFORE TRUNCATE ON journal.admin_aktion
  FOR EACH STATEMENT EXECUTE FUNCTION schutz.unveraenderlich();

CREATE FUNCTION journal.admin_aktion_ablegen(
    p_event_id uuid, p_admin text, p_stufe smallint, p_aktion text, p_grund text,
    p_bestaetigung text, p_it_ticket_id text
) RETURNS void
LANGUAGE plpgsql VOLATILE SECURITY DEFINER
SET search_path = pg_catalog, pg_temp
AS $$
BEGIN
  IF NOT EXISTS (SELECT 1 FROM journal.ereignis e
                  WHERE e.event_id = p_event_id AND e.event_type = 'ADMIN_AKTION') THEN
    RAISE EXCEPTION 'kein Ereignis ADMIN_AKTION %', p_event_id USING ERRCODE = 'check_violation';
  END IF;
  INSERT INTO journal.admin_aktion (event_id, admin, stufe, aktion, grund, bestaetigung, it_ticket_id)
  VALUES (p_event_id, p_admin, p_stufe, p_aktion, p_grund, p_bestaetigung, p_it_ticket_id);
END $$;
ALTER FUNCTION journal.admin_aktion_ablegen(uuid, text, smallint, text, text, text, text) OWNER TO ppc_migrate;
REVOKE ALL ON FUNCTION journal.admin_aktion_ablegen(uuid, text, smallint, text, text, text, text) FROM PUBLIC;
GRANT EXECUTE ON FUNCTION journal.admin_aktion_ablegen(uuid, text, smallint, text, text, text, text) TO ppc_core;
