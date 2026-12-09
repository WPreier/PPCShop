# PPCShop

PPC Webshop nach ShopPlan erstellt.

Planung und Spezifikation: Repository [ShopPlan](https://github.com/wpreier/shopplan) (Stand dieses Codes: Plan 1.0.20).
Simulatoren für Bank und Paketdienst: Repository [ShopTest](https://github.com/wpreier/shoptest).

## Stand

**Version 0.1.2. Stufe 0 „Fundament und interne Auftragsabwicklung“, Modulwoche 1 (Fundament) ohne Staging und Let's Encrypt.**
Was genau umgesetzt ist und was noch fehlt: [docs/stufe-0.md](docs/stufe-0.md). Befund zu `sedat-kern`: [docs/sedat-kern.md](docs/sedat-kern.md).

| Crate | Pfad | Zweck |
|---|---|---|
| `ppc-uhr` | `crates/ppc-uhr` | Systemuhr und Testuhr, die nur vorwärts läuft (ADR-16) |
| `ppc-journal` | `crates/ppc-journal` | Hash-Vertrag v1, kanonisches JSON (RFC 8785), Kettenprüfung, Merkle-Baum (RFC 9162) |
| `ppc-verify` | `crates/ppc-verify` | unabhängiges Prüfprogramm für das Journal, **getrennt geschrieben**, ohne Abhängigkeit zu `ppc-journal` |
| `ppc-db` | `crates/ppc-db` | Migrationslauf mit Protokoll, Prüfsumme und Rückwärtsskript; Buchen über `journal.buchen()`; Journal-Export; TLS 1.3 mit X25519MLKEM768 zur Datenbank, gezählter Rückfall |
| `ppc-core` | `crates/ppc-core` | Kerndienst; derzeit `migrieren`, `zuruecknehmen`, `journal-export` |
| `ppc-ledger` | `crates/ppc-ledger` | Gerüst; Siegel, WORM und Merkle-Bäume folgen in Modulwoche 2 |

| Ordner | Inhalt |
|---|---|
| `migrationen/` | SQL-Migrationen `NNNN_name.sql` mit Rückwärtsskript `NNNN_name.zurueck.sql` |
| `journal/vektoren-v1.json` | 20 feste Testvektoren des Hash-Vertrags (Kap. 40); alle Umsetzungen müssen sie bestehen |
| `ci/` | alle Prüfungen als Skripte, unabhängig von GitHub (ADR-26) |
| `oeffentlich/` | Transparenz- und CRA-Seite, Grundgerüst (`security.txt`) |

## Bauen und prüfen

Rust ab 1.88 (Edition 2024), kein `unsafe`, keine Gleitkommazahlen bei Beträgen (Clippy verbietet `float_arithmetic`).

```sh
ci/pruefen.sh          # Format, Clippy, Tests, Testvektoren mit ppc-verify, Geheimnissuche
ci/db-test.sh          # Datenbank- und TLS-Tests gegen eine Wegwerf-PostgreSQL (ab 16) oder PPC_TEST_DATABASE_URL, dazu Rauchtest
ci/tls-zertifikate.sh  # Test-CA und Serverzertifikat für die TLS-Tests
ci/lieferkette.sh      # cargo-deny, eingebettete SBOM (cargo auditable), CycloneDX
ci/reproduzierbar.sh   # zwei Builds in getrennten Verzeichnissen, Prüfsummen müssen gleich sein

cargo run -p ppc-verify -- vektoren journal/vektoren-v1.json
PPC_DATABASE_URL=… PPC_DATABASE_CA=ca.pem cargo run -p ppc-core -- migrieren
PPC_DATABASE_URL=… PPC_DATABASE_CA=ca.pem cargo run -p ppc-core -- journal-export > journal.jsonl
cargo run -p ppc-verify -- kette journal.jsonl
```

GitHub Actions (`.github/workflows/ci.yml`) ruft nur diese Skripte auf.

## Lizenz

| Teil | Lizenz |
|---|---|
| Programmcode (Rust, C#, Swift, Kotlin, JavaScript, Skripte) | [Apache-2.0](LICENSES/Apache-2.0.txt) (auch `LICENSE`) |
| Dokumentation, CRA- und Transparenzseite (`oeffentlich/`), Rechtshinweise | [CC0 1.0](LICENSES/CC0-1.0.txt), gemeinfrei |

Entscheidung von Wolfgang Preier am 6.12.2026 (ShopPlan, offener Punkt O-44).

Name „PPC“, „Penguin Power Communication“ und das Pinguin-Logo sind von keiner der beiden Lizenzen erfasst (Apache-2.0 Abschnitt 6).
