-- Rückwärtsskript zu 0023: nur zulässig, solange es weder Kunden noch
-- Bestellungen noch Löschungen gibt (Aufbewahrungspflicht, Kap. 39).
DO $$
BEGIN
  IF EXISTS (SELECT 1 FROM kunde.konto) OR EXISTS (SELECT 1 FROM auftrag.bestellung)
     OR EXISTS (SELECT 1 FROM kunde.loeschregister) OR EXISTS (SELECT 1 FROM kunde_gesperrt.zuordnung)
     OR EXISTS (SELECT 1 FROM beleg.nummernkreis WHERE kreis = 'BE') THEN
    RAISE EXCEPTION 'Kunden oder Bestellungen vorhanden: Rückbau von 0023 verweigert';
  END IF;
END $$;
DROP TABLE auftrag.freigabe, auftrag.angaben, auftrag.position, auftrag.bestellung;
DROP TABLE preis.kundenkondition;
DROP TABLE kunde.loeschregister, kunde.adresse, kunde.benutzer, kunde.konto;
DROP TABLE kunde_gesperrt.zuordnung;
DROP FUNCTION kunde_gesperrt.frist_pruefen();
DROP SCHEMA auftrag;
DROP SCHEMA kunde;
DROP SCHEMA kunde_gesperrt;
DELETE FROM beleg.kreis WHERE kreis = 'BE';
