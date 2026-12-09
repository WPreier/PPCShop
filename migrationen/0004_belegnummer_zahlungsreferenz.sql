-- 0004 Belegnummern mit 6 Stellen und numerische Zahlungsreferenz
-- (Vorgabe Wolfgang Preier, 9.12.2026; Algorithmus in docs/zahlungsreferenz.md).
-- Erweitern, dann aufräumen: Funktion ersetzt, neue Funktion; keine Daten geändert.

-- Format: <Kreis>-<Jahr>-<6 Ziffern>, z. B. RE-2027-000001. Über 999999 hinaus
-- wird nicht abgeschnitten, sondern abgelehnt.
CREATE OR REPLACE FUNCTION beleg.naechste_nummer(p_kreis text, p_jahr integer) RETURNS text
LANGUAGE plpgsql VOLATILE SECURITY DEFINER
SET search_path = pg_catalog, pg_temp
AS $$
DECLARE v_n integer;
BEGIN
  INSERT INTO beleg.nummernkreis AS n (kreis, jahr, letzte) VALUES (p_kreis, p_jahr, 1)
  ON CONFLICT (kreis, jahr) DO UPDATE SET letzte = n.letzte + 1
  RETURNING n.letzte INTO v_n;
  IF v_n > 999999 THEN
    RAISE EXCEPTION 'Nummernkreis %-% ist voll (999999)', p_kreis, p_jahr
      USING ERRCODE = 'numeric_value_out_of_range';
  END IF;
  RETURN p_kreis || '-' || p_jahr || '-' || lpad(v_n::text, 6, '0');
END $$;

-- Zahlungsreferenz aus 16 Ziffern: Prüfziffer (ISO 7064 MOD 97-10, wie IBAN),
-- ASCII-Codes der zwei Kreisbuchstaben, Jahr, Nummer.
-- RE-2027-000001 → 82692027000001; 8269202700000100 mod 97 = 5; 98 − 5 = 93
-- → 9382692027000001.
CREATE FUNCTION beleg.zahlungsreferenz(p_nummer text) RETURNS text
LANGUAGE plpgsql IMMUTABLE STRICT
SET search_path = pg_catalog, pg_temp
AS $$
DECLARE
  v_kern numeric;
  v_pz   integer;
BEGIN
  IF p_nummer !~ '^[A-Z]{2}-[0-9]{4}-[0-9]{6}$' OR substr(p_nummer, 9) = '000000' THEN
    RAISE EXCEPTION 'keine Belegnummer: %', p_nummer USING ERRCODE = 'invalid_parameter_value';
  END IF;
  v_kern := (ascii(substr(p_nummer, 1, 1))::text || ascii(substr(p_nummer, 2, 1))::text
             || substr(p_nummer, 4, 4) || substr(p_nummer, 9, 6))::numeric;
  v_pz := 98 - ((v_kern * 100) % 97)::integer;
  RETURN lpad(v_pz::text, 2, '0') || lpad(v_kern::text, 14, '0');
END $$;
ALTER FUNCTION beleg.zahlungsreferenz(text) OWNER TO ppc_migrate;
REVOKE ALL ON FUNCTION beleg.zahlungsreferenz(text) FROM PUBLIC;
GRANT EXECUTE ON FUNCTION beleg.zahlungsreferenz(text) TO ppc_core, ppc_verify;

-- Umkehrung mit Prüfung: liefert die Belegnummer oder NULL, wenn die Prüfziffer
-- nicht stimmt (für den Abgleich von Zahlungseingängen).
CREATE FUNCTION beleg.aus_zahlungsreferenz(p_ref text) RETURNS text
LANGUAGE plpgsql IMMUTABLE STRICT
SET search_path = pg_catalog, pg_temp
AS $$
DECLARE
  v text := regexp_replace(p_ref, '[ -]', '', 'g');
  k1 integer;
  k2 integer;
BEGIN
  IF v !~ '^[0-9]{16}$' OR (substr(v, 3) || substr(v, 1, 2))::numeric % 97 <> 1 THEN
    RETURN NULL;
  END IF;
  k1 := substr(v, 3, 2)::integer;
  k2 := substr(v, 5, 2)::integer;
  IF k1 NOT BETWEEN 65 AND 90 OR k2 NOT BETWEEN 65 AND 90 OR substr(v, 11) = '000000' THEN
    RETURN NULL;
  END IF;
  RETURN chr(k1) || chr(k2) || '-' || substr(v, 7, 4) || '-' || substr(v, 11, 6);
END $$;
ALTER FUNCTION beleg.aus_zahlungsreferenz(text) OWNER TO ppc_migrate;
REVOKE ALL ON FUNCTION beleg.aus_zahlungsreferenz(text) FROM PUBLIC;
GRANT EXECUTE ON FUNCTION beleg.aus_zahlungsreferenz(text) TO ppc_core, ppc_verify;
