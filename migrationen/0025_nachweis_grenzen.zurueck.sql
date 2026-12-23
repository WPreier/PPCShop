-- Rückwärtsskript zu 0025. Nur zulässig, solange es weder Nachweise noch
-- Bestellungen mit Artikelrevision gibt (Aufbewahrungspflicht, Kap. 44 §1).
DO $$ BEGIN
  IF EXISTS (SELECT FROM katalog.nachweis)
     OR EXISTS (SELECT FROM auftrag.position WHERE artikel_revision IS NOT NULL) THEN
    RAISE EXCEPTION 'Nachweise oder Bestellungen vorhanden: Rückbau von 0025 verweigert';
  END IF;
END $$;
DROP TABLE kunde.vereinbarung, betrieb.hoechstgrenze, betrieb.erreichbarkeit;
DROP SCHEMA betrieb;
ALTER TABLE auftrag.position DROP COLUMN artikel_revision, DROP COLUMN nachweis, DROP COLUMN lieferant;
DROP TABLE katalog.nachweis;
DROP TRIGGER revision ON katalog.artikel;
DROP FUNCTION katalog.revision_schreiben();
DROP FUNCTION katalog.revision_daten(katalog.artikel);
DROP TABLE katalog.artikel_revision;
ALTER TABLE katalog.artikel DROP CONSTRAINT artikel_masse_vollstaendig,
    DROP COLUMN gewicht_g, DROP COLUMN laenge_mm, DROP COLUMN breite_mm, DROP COLUMN hoehe_mm;
