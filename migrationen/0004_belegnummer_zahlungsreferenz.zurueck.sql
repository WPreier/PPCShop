-- Rückwärtsskript zu 0004: Zahlungsreferenz entfernen, Nummernformat wie 0002.
-- Nur zulässig, solange keine Belegnummern vergeben sind (sonst wechselte das Format).
DO $$
BEGIN
  IF EXISTS (SELECT 1 FROM beleg.nummernkreis) THEN
    RAISE EXCEPTION 'Belegnummern vorhanden: Rückbau von 0004 verweigert';
  END IF;
END $$;
DROP FUNCTION beleg.aus_zahlungsreferenz(text);
DROP FUNCTION beleg.zahlungsreferenz(text);
CREATE OR REPLACE FUNCTION beleg.naechste_nummer(p_kreis text, p_jahr integer) RETURNS text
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
