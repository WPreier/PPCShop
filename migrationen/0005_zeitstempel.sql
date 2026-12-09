-- 0005 Qualifizierte Zeitstempel der Siegel (ShopPlan Kap. 06, O-21, V-39).
-- Erweitern, dann aufräumen: nur neue Tabelle und Funktion.
--
-- Ein Zeitstempel (RFC 3161) bestätigt, dass der Hash eines Siegels zu einer
-- bestimmten Zeit vorlag. Geprüft wird das Token von ppc-ledger vor der Ablage
-- und unabhängig davon von jedem, der die Datei siegel-NNNNNN.tsr hat.

CREATE TABLE journal.zeitstempel (
    siegel_nr     bigint      PRIMARY KEY,         -- Bezug prüft zeitstempel_ablegen (kein FK, wie bei journal.siegel)
    koerper_hash  bytea       NOT NULL CHECK (length(koerper_hash) = 32),
    token         bytea       NOT NULL CHECK (length(token) BETWEEN 100 AND 65536),
    zeit          timestamptz NOT NULL,            -- genTime des Anbieters
    tsa           text        NOT NULL CHECK (length(tsa) BETWEEN 1 AND 500),
    seriennummer  text        NOT NULL CHECK (seriennummer ~ '^[0-9a-f]{1,80}$'),
    richtlinie    text        NOT NULL CHECK (richtlinie ~ '^[0-9]+(\.[0-9]+)+$'),
    abgelegt_am   timestamptz NOT NULL DEFAULT clock_timestamp()
);
ALTER TABLE journal.zeitstempel OWNER TO ppc_migrate;
REVOKE ALL ON journal.zeitstempel FROM PUBLIC;
GRANT SELECT ON journal.zeitstempel TO ppc_ledger, ppc_core, ppc_verify;
CREATE TRIGGER kein_update BEFORE UPDATE OR DELETE ON journal.zeitstempel
  FOR EACH ROW EXECUTE FUNCTION schutz.unveraenderlich();
CREATE TRIGGER kein_truncate BEFORE TRUNCATE ON journal.zeitstempel
  FOR EACH STATEMENT EXECUTE FUNCTION schutz.unveraenderlich();

-- Legt den Zeitstempel zu einem Siegel ab; der Hash muss zum Siegel passen.
CREATE FUNCTION journal.zeitstempel_ablegen(
    p_siegel_nr bigint, p_koerper_hash bytea, p_token bytea, p_zeit timestamptz,
    p_tsa text, p_seriennummer text, p_richtlinie text
) RETURNS void
LANGUAGE plpgsql VOLATILE SECURITY DEFINER
SET search_path = pg_catalog, pg_temp
AS $$
BEGIN
  IF NOT EXISTS (SELECT 1 FROM journal.siegel s
                  WHERE s.nr = p_siegel_nr AND s.koerper_hash = p_koerper_hash) THEN
    RAISE EXCEPTION 'Zeitstempel passt zu keinem Siegel %', p_siegel_nr USING ERRCODE = 'check_violation';
  END IF;
  INSERT INTO journal.zeitstempel (siegel_nr, koerper_hash, token, zeit, tsa, seriennummer, richtlinie)
  VALUES (p_siegel_nr, p_koerper_hash, p_token, p_zeit, p_tsa, p_seriennummer, p_richtlinie);
END $$;
ALTER FUNCTION journal.zeitstempel_ablegen(bigint, bytea, bytea, timestamptz, text, text, text) OWNER TO ppc_migrate;
REVOKE ALL ON FUNCTION journal.zeitstempel_ablegen(bigint, bytea, bytea, timestamptz, text, text, text) FROM PUBLIC;
GRANT EXECUTE ON FUNCTION journal.zeitstempel_ablegen(bigint, bytea, bytea, timestamptz, text, text, text) TO ppc_ledger;
