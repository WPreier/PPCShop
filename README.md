# PPCShop

[AP-11 · Warteschlange](docs/ap11.md)

[AP-12 · Mailtest ohne Zustellung](docs/ap12.md)

[English](en/README.md) · [Serverkonsole](docs/console.md) · [Sprachen](docs/sprachen.md)

[AP-10 und CSV-Vorlagen](docs/ap10.md) · Co-Autor: OpenAI Codex

PPC Webshop nach ShopPlan erstellt.

Planung und Spezifikation: Repository [ShopPlan](https://github.com/wpreier/shopplan) (Stand dieses Codes: Plan 1.0.45, [Abnahmeaufträge](docs/abnahme.md)).
Simulatoren für Bank und Paketdienst: Repository [ShopTest](https://github.com/wpreier/shoptest).

## Stand

**Version 0.8.34. Modulwoche 3 umfasst den Belegkern ([Belege](docs/belege.md)). Stufe 0 „Fundament und interne Auftragsabwicklung“: Modulwoche 1 (ohne Staging und Let's Encrypt) und Modulwoche 2 (Siegel, Nummernkreise mit Zahlungsreferenz, Exporte, Admin-Aktionen, täglicher Lauf, Seite `/seal/`, Zeitstempel, WORM und Signierdienst; echte Anbieter noch offen, geprüft gegen die ShopTest-Simulatoren). Dazu die Anbindung von CRADiPa (`ppc-cradipa`, Vertrag SD-04 bis SD-09, getestet gegen das echte CRADiPa) und Modulwoche 4 Katalog und Preise (Artikel mit bis zu 10 Bildern und einer 3D-Ansicht, Preislisten der Distributoren, Kalkulation, Schutzregeln, Freigabe) mit Kompatibilitätsprüfung, Lägern, Verfügbarkeit K-07 und der Seite „Offene Punkte“. Aus Modulwoche 5 der Kern der Admin-API (`ppc-admin`: Passkeys, vier Admin-Stufen, Sitzungen, nur Büronetz) und die Anbindung an das IT-Ticketsystem ([Ticketsystem](docs/schnittstellen/ticketsystem.md), geprüft gegen den Simulator).**
Was genau umgesetzt ist und was noch fehlt: [docs/stufe-0.md](docs/stufe-0.md). Befund zu `sedat-kern`: [docs/sedat-kern.md](docs/sedat-kern.md). Täglicher Siegellauf: [docs/betrieb-siegel.md](docs/betrieb-siegel.md). Katalog und Preise: [docs/katalog-preis.md](docs/katalog-preis.md). Läger, Kompatibilität, offene Punkte: [docs/lager-kompat.md](docs/lager-kompat.md). Admin-API: [docs/admin-api.md](docs/admin-api.md). Kunden und Aufträge auf Rechnung: [docs/kunden-auftraege.md](docs/kunden-auftraege.md).

| Crate | Pfad | Zweck |
|---|---|---|
| `ppc-uhr` | `crates/ppc-uhr` | Systemuhr und Testuhr, die nur vorwärts läuft (ADR-16) |
| `ppc-journal` | `crates/ppc-journal` | Hash-Vertrag v1, kanonisches JSON (RFC 8785), Kettenprüfung, Merkle-Baum (RFC 9162) |
| `ppc-verify` | `crates/ppc-verify` | unabhängiges Prüfprogramm für Journal und Siegel, **getrennt geschrieben**, ohne Abhängigkeit zu `ppc-journal`, Signaturprüfung mit RustCrypto |
| `ppc-db` | `crates/ppc-db` | Migrationslauf mit Protokoll, Prüfsumme und Rückwärtsskript; Buchen über `journal.buchen()`; Journal-Export; Exporte und Admin-Aktionen (Stufen, IT-Ticket); TLS 1.3 mit X25519MLKEM768 zur Datenbank, gezählter Rückfall |
| `ppc-core` | `crates/ppc-core` | Kerndienst; derzeit `migrieren`, `zuruecknehmen`, `journal-export`, `preise-berechnen`, `preisfristen`, `bestellungen-ablaufen`, `beleg-erzeugen`, `belege-archivieren` |
| `ppc-siegel` | `crates/ppc-siegel` | Siegelformat v1, Schlüsselpaare je Zweck, Signatur Ed25519 + ML-DSA-65 (AWS-LC) |
| `ppc-signer` | `crates/ppc-signer` | Signierdienst: signiert nur lückenlos anschließende Siegel, Protokoll; CLI für Schlüssel und Siegel |
| `ppc-ledger` | `crates/ppc-ledger` | siegelt das Journal (Merkle-Wurzel der Belege), legt Siegel ab, schreibt `seal-NNNNNN.json` und die Seite `/seal/`, holt Zeitstempel, legt im WORM ab, bucht SIEGEL_VEROEFFENTLICHT |
| `ppc-beleg` | `crates/ppc-beleg` | Belegnummern und numerische Zahlungsreferenz (MOD 97-10) |
| `ppc-netz` | `crates/ppc-netz` | gemeinsamer HTTP-Client (rustls mit AWS-LC) |
| `ppc-zeitstempel` | `crates/ppc-zeitstempel` | RFC-3161-Zeitstempel holen und prüfen |
| `ppc-worm` | `crates/ppc-worm` | WORM-Ablage über S3 Object Lock (SigV4) |
| `ppc-cradipa` | `crates/ppc-cradipa` | Anbindung von CRADiPa (CCE v0.1, HMAC v1, Rückfall, Katalog-API), Vertrag `docs/schnittstellen/cradipa.md` |
| `ppc-preis` | `crates/ppc-preis` | Preisrechnung ganzzahlig: Kalkulation, Rundung, Rabattreihenfolge, Staffel, 30-Tage-Tiefstpreis, Schutzregel ±5 %, Lieferantenwahl |
| `ppc-katalog` | `crates/ppc-katalog` | Artikel, Hersteller, Gruppen, Medien (10 Bilder + 3D), Preislisten (`ppc-feed`), Preisläufe, Freigabe, Fristen, Merkmale und Kompatibilität mit der Datenbank |
| `ppc-kompat` | `crates/ppc-kompat` | Merkmalsvorlagen und Regel-Engine der Kompatibilitätsprüfung (KOM-01, KOM-02) |
| `ppc-aufgabe` | `crates/ppc-aufgabe` | Seite „Offene Punkte“: Typenkatalog, ein Punkt je Typ und Bezug; Client und Empfang für das IT-Ticketsystem ([Vertrag](docs/schnittstellen/ticketsystem.md)) |
| `ppc-lager` | `crates/ppc-lager` | Läger, Lagerorte, Bestand, Reservierungen, Umlagerung, Lagerregel, Verfügbarkeit K-07, Nachbestellvorschlag |
| `ppc-kunde` | `crates/ppc-kunde` | Kunden: Konto, Firmenbenutzer mit Freigaberecht und Budget, Adressen, Konditionen, Sperre, Löschantrag |
| `ppc-auftrag` | `crates/ppc-auftrag` | Aufträge auf Rechnung: Kassenstand, Bestellgrenze, Freigaben, Annahme, Fristen ([docs/kunden-auftraege.md](docs/kunden-auftraege.md)) |
| `ppc-docgen` | `crates/ppc-docgen` | Belege als PDF/A-3b mit Typst, E-Rechnung ebInterface 6.1 und Factur-X eingebettet, Peppol-UBL, EPC-QR, Ablage mit Hash im Journal und WORM ([docs/belege.md](docs/belege.md)) |
| `ppc-admin` | `crates/ppc-admin` | Admin-API: Passkey-Anmeldung (WebAuthn), vier Admin-Stufen, Sitzungen, Vorgänge der Stufe 4, nur Büronetz |
| `ppc-sprache` | `crates/ppc-sprache` | englische Fassung der Meldungen bei der Ausgabe ([docs/sprachen.md](docs/sprachen.md)) |

| Ordner | Inhalt |
|---|---|
| `migrationen/` | SQL-Migrationen `NNNN_name.sql` mit Rückwärtsskript `NNNN_name.zurueck.sql` (0001 Journal, 0002 Siegel und Nummernkreise, 0003 Exporte und Admin-Aktionen, 0004 Belegnummer 6-stellig und Zahlungsreferenz, 0005 Zeitstempel, 0006 CRADiPa-Nachweise, 0007 Katalog, Einkauf, Preis, 0008 Läger, Merkmale, offene Punkte, 0009 Belege, 0010 Admin-Zugang, 0011 bis 0022 ShopLab, 0023 Kunden und Aufträge, 0024 IT-Tickets, 0025 Nachweise und Höchstgrenzen) |
| `journal/vektoren-v1.json` | 20 feste Testvektoren des Hash-Vertrags (Kap. 40); alle Umsetzungen müssen sie bestehen |
| `ci/` | alle Prüfungen als Skripte, unabhängig von GitHub (ADR-26) |
| `betrieb/` | täglicher Siegellauf (`siegel-taeglich.sh`) mit systemd-Dienst und -Timer, Ticketlauf und Empfang der Ticketmeldungen |
| `oeffentlich/` | Transparenz- und CRA-Seite, Grundgerüst (`security.txt`); Shop-FAQ (`faq/`) |
| `sicherheit/` | Bewertungen von Sicherheitsmeldungen, Audits ([Verfahren](docs/sicherheitsaudit.md), [SECURITY.md](SECURITY.md)) |
| `sprachen/` | Texte aller Oberflächen je Sprache und englische Meldungen ([docs/sprachen.md](docs/sprachen.md)) |
| `vorlagen/` | Typst-Vorlage der Belege (`belege/beleg.typ`) und Schrift Source Sans 3 (`schriften/`) |
| `docs/schnittstellen/` | Verträge SD-01 bis SD-03 zu Signierdienst, Zeitstempel und WORM |

## Bauen und prüfen

Rust ab 1.88 (Edition 2024; `ppc-docgen` und damit `ppc-core` wegen Typst ab 1.92), kein `unsafe`, keine Gleitkommazahlen bei Beträgen (Clippy verbietet `float_arithmetic`).

```sh
ci/pruefen.sh          # Format, Clippy, Tests, Testvektoren mit ppc-verify, Sprachen, Geheimnissuche
ci/db-test.sh          # Datenbank- und TLS-Tests gegen eine Wegwerf-PostgreSQL (ab 16) oder PPC_TEST_DATABASE_URL, dazu Rauchtest
ci/sicherheitsbericht.sh # Sicherheitsbericht nach CRA (Ampel, Markdown + JSON), online auf dem Zweig sicherheitsberichte
ci/sim-test.sh         # Siegellauf gegen die ShopTest-Simulatoren (SHOPTEST=../shoptest), mit Störungen
ci/ticket-test.sh      # Ticket-Client und Empfang gegen ticket-sim aus ShopTest, mit Störungen
ci/belege-pruefen.sh   # Belege: veraPDF PDF/A-3b, XML-Schema, Schematron EN 16931 und Peppol (Java, Maven)
ci/cradipa-test.sh     # Vertrag SD-04 bis SD-07 gegen das echte CRADiPa (CRADIPA=../cradipa, fester Commit)
ci/tls-zertifikate.sh  # Test-CA und Serverzertifikat für die TLS-Tests
ci/lieferkette.sh      # cargo-deny, eingebettete SBOM (cargo auditable), CycloneDX
ci/reproduzierbar.sh   # zwei Builds in getrennten Verzeichnissen, Prüfsummen müssen gleich sein

cargo run -p ppc-verify -- vektoren journal/vektoren-v1.json
PPC_DATABASE_URL=… PPC_DATABASE_CA=ca.pem cargo run -p ppc-core -- migrieren
PPC_DATABASE_URL=… PPC_DATABASE_CA=ca.pem cargo run -p ppc-core -- journal-export > journal.jsonl
cargo run -p ppc-verify -- kette journal.jsonl
cargo run -p ppc-signer -- schluessel-erzeugen journal-2027-1 journal schluessel/
PPC_SIGNER_SCHLUESSEL=schluessel/journal-2027-1.geheim.json PPC_SIGNER_ZUSTAND=signer/ \
  PPC_DATABASE_URL=… cargo run -p ppc-ledger -- siegeln seal/
cargo run -p ppc-verify -- siegel seal/ journal.jsonl schluessel/journal-2027-1.oeffentlich.json
cargo run -p ppc-ledger -- siegel-seite seal/ index.html
PPC_DATABASE_URL=… cargo run -p ppc-ledger -- veroeffentlicht seal/seal-000001.json siegel_repo ppcshop-seal@<commit>
PPC_DATABASE_URL=… cargo run -p ppc-katalog --bin ppc-feed -- einlesen <lieferant> preisliste.csv
PPC_DATABASE_URL=… cargo run -p ppc-core -- preise-berechnen <lieferant>
```

GitHub Actions (`.github/workflows/ci.yml`) ruft nur diese Skripte auf.

## Lizenz

| Teil | Lizenz |
|---|---|
| Programmcode (Rust, C#, Swift, Kotlin, JavaScript, Skripte) | [Apache-2.0](LICENSES/Apache-2.0.txt) (auch `LICENSE`) |
| Schrift Source Sans 3 (`vorlagen/schriften/`) | [SIL OFL 1.1](vorlagen/schriften/LICENSE-SourceSans3.md) |
| Dokumentation, CRA- und Transparenzseite (`oeffentlich/`), Rechtshinweise | [CC0 1.0](LICENSES/CC0-1.0.txt), gemeinfrei |

Entscheidung von Wolfgang Preier am 6.12.2026 (ShopPlan, offener Punkt O-44).

Name „PPC“, „Penguin Power Communication“ und das Pinguin-Logo sind von keiner der beiden Lizenzen erfasst (Apache-2.0 Abschnitt 6).

Co-Autoren: OpenAI Codex, Google Antigravity (Gemini)

Deutsche und englische Dokumente gemeinsam pflegen. Sprachpaare mit `node ci/languages.mjs` prüfen. Optional eine Git-Referenz als Vergleichsbasis angeben.
