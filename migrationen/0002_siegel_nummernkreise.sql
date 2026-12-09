-- 0002 Siegel und Nummernkreise (ShopPlan Kap. 06 Ebene 3, Modulwoche 2).
-- Erweitern, dann aufräumen: nur neue Tabellen und Funktionen.

-- Siegel des Journals. Nur über journal.siegel_ablegen(); unveränderlich wie das Journal.
CREATE TABLE journal.siegel (
    nr            bigint      PRIMARY KEY CHECK (nr >= 1),
    von_seq       bigint      NOT NULL,
    bis_seq       bigint      NOT NULL,      -- Bezug prüft siegel_ablegen (kein FK, damit TRUNCATE am Schutz-Trigger scheitert)
    letzter_hash  bytea       NOT NULL CHECK (length(letzter_hash) = 32),
    koerper_kanon bytea       NOT NULL,      -- kanonisches JSON des Siegelkörpers (ohne Domänentrenner)
    koerper_hash  bytea       NOT NULL CHECK (length(koerper_hash) = 32),
    ed25519       bytea       NOT NULL CHECK (length(ed25519) = 64),
    ml_dsa_65     bytea       NOT NULL CHECK (length(ml_dsa_65) = 3309),
    schluessel    text        NOT NULL,
    abgelegt_am   timestamptz NOT NULL DEFAULT clock_timestamp(),
    CHECK (bis_seq >= von_seq)
);
ALTER TABLE journal.siegel OWNER TO ppc_migrate;
REVOKE ALL ON journal.siegel FROM PUBLIC;
GRANT SELECT ON journal.siegel TO ppc_ledger, ppc_core, ppc_verify;

CREATE TRIGGER kein_update BEFORE UPDATE OR DELETE ON journal.siegel
  FOR EACH ROW EXECUTE FUNCTION schutz.unveraenderlich();
CREATE TRIGGER kein_truncate BEFORE TRUNCATE ON journal.siegel
  FOR EACH STATEMENT EXECUTE FUNCTION schutz.unveraenderlich();

-- Legt ein signiertes Siegel ab. Prüft den lückenlosen Anschluss und dass der
-- Bereich genau dem Journal entspricht. Die Signaturen prüft ppc-verify.
CREATE FUNCTION journal.siegel_ablegen(
    p_nr bigint, p_von_seq bigint, p_bis_seq bigint, p_letzter_hash bytea,
    p_koerper_kanon bytea, p_ed25519 bytea, p_ml_dsa_65 bytea, p_schluessel text,
    p_vorgaenger bytea
) RETURNS bytea
LANGUAGE plpgsql VOLATILE SECURITY DEFINER
SET search_path = pg_catalog, pg_temp
AS $$
DECLARE
  v_letztes journal.siegel%ROWTYPE;
  v_hash    bytea;
BEGIN
  PERFORM pg_advisory_xact_lock(1347437395);   -- 'PPCS'
  SELECT * INTO v_letztes FROM journal.siegel s ORDER BY s.nr DESC LIMIT 1;
  IF FOUND THEN
    IF p_nr <> v_letztes.nr + 1 OR p_von_seq <> v_letztes.bis_seq + 1 THEN
      RAISE EXCEPTION 'Siegel % schließt nicht an Siegel % an', p_nr, v_letztes.nr
        USING ERRCODE = 'check_violation';
    END IF;
    IF p_vorgaenger IS DISTINCT FROM v_letztes.koerper_hash THEN
      RAISE EXCEPTION 'Vorgänger-Hash passt nicht zu Siegel %', v_letztes.nr USING ERRCODE = 'check_violation';
    END IF;
  ELSIF p_nr <> 1 OR p_von_seq <> 1
        OR p_vorgaenger IS DISTINCT FROM '\x0000000000000000000000000000000000000000000000000000000000000000'::bytea THEN
    RAISE EXCEPTION 'erstes Siegel muss nr 1 ab seq 1 mit Null-Vorgänger sein' USING ERRCODE = 'check_violation';
  END IF;
  IF NOT EXISTS (SELECT 1 FROM journal.ereignis e WHERE e.seq = p_bis_seq AND e.hash = p_letzter_hash) THEN
    RAISE EXCEPTION 'letzter_hash passt nicht zu seq %', p_bis_seq USING ERRCODE = 'check_violation';
  END IF;
  v_hash := sha256('\x5050432d53494547454c0001'::bytea || p_koerper_kanon);   -- "PPC-SIEGEL" 0x00 0x01
  INSERT INTO journal.siegel (nr, von_seq, bis_seq, letzter_hash, koerper_kanon, koerper_hash,
                              ed25519, ml_dsa_65, schluessel)
  VALUES (p_nr, p_von_seq, p_bis_seq, p_letzter_hash, p_koerper_kanon, v_hash,
          p_ed25519, p_ml_dsa_65, p_schluessel);
  RETURN v_hash;
END $$;
ALTER FUNCTION journal.siegel_ablegen(bigint, bigint, bigint, bytea, bytea, bytea, bytea, text, bytea) OWNER TO ppc_migrate;
REVOKE ALL ON FUNCTION journal.siegel_ablegen(bigint, bigint, bigint, bytea, bytea, bytea, bytea, text, bytea) FROM PUBLIC;
GRANT EXECUTE ON FUNCTION journal.siegel_ablegen(bigint, bigint, bigint, bytea, bytea, bytea, bytea, text, bytea) TO ppc_ledger;

-- Nummernkreise für Belege: lückenlos, weil die Nummer in der Transaktion des
-- Belegs vergeben wird (Zeilensperre bis zum Ende; Rollback gibt sie zurück).
CREATE SCHEMA beleg AUTHORIZATION ppc_migrate;
REVOKE ALL ON SCHEMA beleg FROM PUBLIC;
GRANT USAGE ON SCHEMA beleg TO ppc_core, ppc_verify;

CREATE TABLE beleg.kreis (
    kreis       text PRIMARY KEY CHECK (kreis ~ '^[A-Z]{2}$'),
    bezeichnung text NOT NULL
);
ALTER TABLE beleg.kreis OWNER TO ppc_migrate;
GRANT SELECT ON beleg.kreis TO ppc_core, ppc_verify;
-- Vorschlag; endgültig mit der Steuerberatung (O-40).
INSERT INTO beleg.kreis (kreis, bezeichnung) VALUES
    ('AN', 'Angebot'),
    ('AU', 'Auftrag'),
    ('RE', 'Rechnung'),
    ('GU', 'Gutschrift'),
    ('LS', 'Lieferschein'),
    ('MA', 'Mahnung');

CREATE TABLE beleg.nummernkreis (
    kreis  text    NOT NULL REFERENCES beleg.kreis (kreis),
    jahr   integer NOT NULL CHECK (jahr BETWEEN 2026 AND 2999),
    letzte integer NOT NULL CHECK (letzte >= 1),
    PRIMARY KEY (kreis, jahr)
);
ALTER TABLE beleg.nummernkreis OWNER TO ppc_migrate;
GRANT SELECT ON beleg.nummernkreis TO ppc_core, ppc_verify;
CREATE TRIGGER kein_loeschen BEFORE DELETE ON beleg.nummernkreis
  FOR EACH ROW EXECUTE FUNCTION schutz.unveraenderlich();
CREATE TRIGGER kein_truncate BEFORE TRUNCATE ON beleg.nummernkreis
  FOR EACH STATEMENT EXECUTE FUNCTION schutz.unveraenderlich();

-- Format: <Kreis>-<Jahr>-<laufende Nummer, mindestens 5 Stellen>, z. B. RE-2027-00001.
CREATE FUNCTION beleg.naechste_nummer(p_kreis text, p_jahr integer) RETURNS text
LANGUAGE plpgsql VOLATILE SECURITY DEFINER
SET search_path = pg_catalog, pg_temp
AS $$
DECLARE v_n integer;
BEGIN
  INSERT INTO beleg.nummernkreis AS n (kreis, jahr, letzte) VALUES (p_kreis, p_jahr, 1)
  ON CONFLICT (kreis, jahr) DO UPDATE SET letzte = n.letzte + 1
  RETURNING n.letzte INTO v_n;
  RETURN p_kreis || '-' || p_jahr || '-' || lpad(v_n::text, 5, '0');
END $$;
ALTER FUNCTION beleg.naechste_nummer(text, integer) OWNER TO ppc_migrate;
REVOKE ALL ON FUNCTION beleg.naechste_nummer(text, integer) FROM PUBLIC;
GRANT EXECUTE ON FUNCTION beleg.naechste_nummer(text, integer) TO ppc_core;
