# Änderungen

## 0.2.1 (9.12.2026)

Wer: Claude im Auftrag von Wolfgang Preier. Was: Stufe 0, Rest von Modulwoche 2.

* Migration 0003: `journal.export` und `journal.admin_aktion`, unveränderlich, Ablage nur zusammen mit dem passenden Ereignis.
* `ppc_db::protokoll`: Admin-Aktionen der Stufen 2 bis 4 mit Bestätigung und IT-Ticket (Kap. 41, Kap. 48); Exporte.
* `ppc-ledger veroeffentlicht`: SIEGEL_VEROEFFENTLICHT mit Commit bzw. WORM-Ziel, wiederholbar ohne Doppelbuchung.
* `ppc-ledger siegel-seite`: statische Seite `/siegel/`.
* `betrieb/siegel-taeglich.sh` mit systemd-Dienst und -Timer (02:15 Wiener Zeit); Einrichtung in `docs/betrieb-siegel.md`.
* Rauchtest um den täglichen Lauf gegen ein lokales Git-Repository erweitert.

## 0.2.0 (9.12.2026)

Wer: Claude im Auftrag von Wolfgang Preier. Was: Stufe 0, Modulwoche 2 (Siegel, Nummernkreise).

* `ppc-siegel`: Siegelformat v1, Ed25519 + ML-DSA-65 (AWS-LC), beide Signaturen Pflicht.
* `ppc-signer`: Signierdienst mit Schlüsseln je Zweck, Anschlussprüfung und Protokoll; CLI.
* `ppc-ledger siegeln` und `siegel-export`; Merkle-Wurzel über die Beleg-Hashes.
* Migration 0002: `journal.siegel` mit `journal.siegel_ablegen()`, Schema `beleg` mit lückenlosen Nummernkreisen.
* `ppc-verify siegel`: Prüfung ohne Shop mit RustCrypto (`ed25519-dalek` 3, `ml-dsa`).
* Journal-Export mit `doc_sha256`; Rauchtest bis zur Siegelprüfung.
* `ed25519-dalek` 3 wegen RUSTSEC-2026-0620 in `curve25519-dalek` 4.

## 0.1.2 (9.12.2026)

Wer: Claude im Auftrag von Wolfgang Preier. Was: Durchsicht nach Woche 1.

* `ppc-core journal-export`: Journal als JSON Lines für `ppc-verify kette` (Kap. 06 Ebene 4).
* Rauchtest in `ci/db-test.sh`: migrieren, buchen, exportieren, prüfen.
* `docs/sedat-kern.md`: Befund zu sedat 0.2.14 und Lücken SK-1 bis SK-5.
* README und `docs/stufe-0.md` auf Stand gebracht (Kap. 05 nennt PostgreSQL 18 bereits; Tests auf 16 und 18).
* Bestätigung der 21 Typen `nur_information` (Wolfgang Preier, 9.12.2026).

## 0.1.1 (9.12.2026)

Wer: Claude im Auftrag von Wolfgang Preier. Was: Stufe 0, Woche 1, TLS zur Datenbank.

* `ppc_db::verbindung`: TLS 1.3 mit X25519MLKEM768 zuerst, klassischer Rückfall nur mit Schalter und gezählt (ADR-30).
* `ppc-core migrieren` über das Netz nur mit TLS (`PPC_DATABASE_CA`).
* `ci/tls-zertifikate.sh`, TLS-Tests in `ci/db-test.sh`, CI-Job gegen PostgreSQL 18 mit OpenSSL 3.5.

## 0.1.0 (9.12.2026)

Wer: Claude im Auftrag von Wolfgang Preier. Was: Stufe 0, Modulwoche 1, erster Teil (ShopPlan 1.0.20).

* Rust-Workspace mit `ppc-uhr`, `ppc-journal`, `ppc-verify`, `ppc-db`, `ppc-core`, `ppc-ledger`.
* Hash-Vertrag v1 in Rust, SQL und (getrennt geschrieben) in `ppc-verify`; 20 feste Testvektoren `journal/vektoren-v1.json`.
* Migration 0001: Rollen, Journal, Typenverzeichnis, `journal.buchen()`, Schutz-Trigger, DDL- und DROP-Sperre; Rückwärtsskript.
* Datenbanktests JOU-01, JOU-02, JOU-04, Idempotenz, gemeinsame Transaktion.
* CI-Skripte unabhängig von GitHub und GitHub-Workflow: Format, Clippy, Tests, Datenbanktests, Geheimnissuche, cargo-deny, SBOM, reproduzierbarer Build.
* `jiff` statt `chrono` (RUSTSEC-2026-0543), Rust ab 1.88 (RUSTSEC-2026-0385 in `ctutils`).
* Grundgerüst der Transparenzseite mit `security.txt`.
