-- 0006: Ereignistypen für die Nachweise aus CRADiPa (ShopPlan Kap. 50, SD-04 bis SD-08 Weg 1).
-- Alle sind reine Information: sie ändern keine Bestände, Forderungen oder Guthaben.
-- Die Hashes der Nachweise stehen in doc_sha256 und gehen so in den Merkle-Baum
-- des Tagessiegels (PPC-Seals, Repository ppcshop-siegel).
INSERT INTO journal.typ (name, schema_version_max, nur_information) VALUES
    ('COMPLIANCE_GEPRUEFT', 1, true),   -- SD-04: Umschlag (CCE-Hash), Land, Ampel, Regelstand
    ('VERPACKUNG_BEWERTET', 1, true),   -- SD-05: Karton, Leerraum, PPWR Art. 24
    ('EPR_GEBUCHT', 1, true),           -- SD-05: Masse je Sendung, Land, Material
    ('EPR_MONATSBELEG', 1, true),       -- SD-05: Monatsbeleg (Hash) aus der EPR-Summe
    ('MELDUNG_ENTWURF', 1, true),       -- SD-06: ENISA-Entwurf (Hash), Stufe
    ('MELDUNG_ABGESCHICKT', 1, true),   -- SD-06: von Wolfgang abgeschickt (Stufe 3)
    ('NACHWEIS_ERFASST', 1, true);      -- SD-08: SBOM-Commitment, SD-JWT, ZK-Beweis
