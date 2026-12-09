# Änderungen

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
