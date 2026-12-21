# Sicherheitsbericht PPCShop 0.8.28

Erstellt 2026-12-21T18:53:54Z aus Commit `412db62e2e58`. Ampel: **GRÜN**.

Grundlage: Cyber Resilience Act (Verordnung (EU) 2024/2847), Anhang I Teil II: Komponenten erfassen (SBOM), Schwachstellen erkennen, bewerten, zeitnah beheben und dokumentieren. Der Bericht entsteht automatisch; die Bewertungen stammen aus `sicherheit/bewertungen.toml`.

| Prüfung | Ergebnis |
|---|---|
| Komponenten | 20 eigene, 451 fremde Rust-Pakete (vollständige SBOM als CycloneDX im CI-Lauf „Lieferkette“) |
| Schwachstellen (RustSec) | 0 gemeldet, davon offen 0 |
| nicht gepflegt / zurückgezogen / Hinweise | 0, davon unbewertet 0 |
| Lizenzen und Quellen (cargo deny) | in Ordnung |
| Geheimnisse im Repository | keine gefunden |
| Werkzeuge | rustc 1.100.1 (20ddd0171 2026-11-25); cargo-deny 0.22.3 |

## Meldungen

Keine Meldungen.

## Bedeutung der Ampel

* **GRÜN:** keine offene Schwachstelle, alles bewertet.
* **ORANGE:** unbewertete Hinweise (nicht gepflegt, zurückgezogen) oder Lizenzfehler: binnen 7 Tagen bewerten.
* **ROT:** offene oder unbewertete Schwachstelle oder Geheimnis im Repository: sofort handeln; aktiv ausgenutzte Schwachstellen meldet der Hersteller binnen 24 Stunden an ENISA/CSIRT (CRA Art. 14).
