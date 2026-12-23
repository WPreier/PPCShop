# Stufe 0: Stand der Umsetzung

[AP-10 und CSV-Vorlagen](ap10.md) · Co-Autor: OpenAI Codex

Aktuelle Version 0.8.33 · [Abnahmeaufträge](abnahme.md) · [Sprachen](sprachen.md) · Stand je Modulwoche: Abschnitt „Offen in Stufe 0“ unten und ShopPlan Kap. 17 „Stand der Umsetzung“

Historischer Ausgangsstand 0.3.0 (Modulwoche 1 ohne Staging und Let's Encrypt; Modulwoche 2 Siegel, Nummernkreise mit 6 Stellen und Zahlungsreferenz, Exporte, Admin-Aktionen, täglicher Lauf, Seite /seal/, Zeitstempel, WORM und Signierdienst im Netz gegen Simulatoren; echte Anbieter offen).

Bezug: ShopPlan 1.0.40 (Tabellen der Wochen 1 und 2 nach Plan 1.0.20), Kap. 17 (Stufe 0 „Fundament und interne Auftragsabwicklung“, Modulwochen 1 bis 6), Kap. 06 (Journal), Kap. 36 (Release und Rückfall), Kap. 40 (Hash-Vertrag), Kap. 46 (Lieferkette).

Abnahmekriterien der Stufe 0 laut Kap. 17: Hash-Vektoren bestanden; Testimport bei der Steuerberatung fehlerfrei; Wechsel auf D2 und Wiederherstellung aus D3 je einmal geübt; Löschregister nachgespielt (DSG-05).

## Modulwoche 1 (Versionen 0.1.0 bis 0.1.2, 9.12.2026)

| Plan | Umsetzung | Nachweis |
|---|---|---|
| Hash-Vertrag Ereignis-Version 1 (Kap. 40) | `ppc_journal::hash`, SQL-Funktion `journal.hash_v1`, eigene Umsetzung in `ppc-verify` | alle drei bestehen `journal/vektoren-v1.json` (20 Ereignisse) |
| Testdatei `journal/vektoren-v1.json` (Kap. 40) | 20 Ereignisse als Kette; Sonderfälle der Kanonisierung (Schlüsselreihenfolge nach UTF-16, Steuerzeichen, Emoji, Umlaute in der Geschäftsreferenz, Zahl 2^53−1, unbekannter Typ mit Schema-Version 7) | Tests in `ppc-journal`, `ppc-verify`, `ppc-db` |
| Kanonisches JSON RFC 8785, keine Gleitkommazahlen (Kap. 40) | `ppc_journal::kanon`; lehnt Gleitkommazahlen und Zahlen über ±(2^53−1) ab | Beispiel aus RFC 8785 3.2.3 als Test |
| Merkle-Baum wie RFC 9162 (Kap. 40) | `ppc_journal::merkle` (Wurzel, Inklusionsbeweis, Prüfung) | Beweise für Baumgrößen 1 bis 17 |
| Rollen, Schemas, Ereignistabelle, Schutz-Trigger, DDL- und DROP-Sperre (Kap. 06 Ebene 1) | `migrationen/0001_journal.sql` | JOU-01: Anwendungsrollen dürfen nichts ändern; auch der Superuser scheitert am Trigger; DDL nur in Migration |
| Schreibweg `journal.buchen()` in derselben Transaktion (O-79) | `SECURITY DEFINER`, Eigentümer `ppc_ledger`, `ppc_core` nur `EXECUTE`; `seq` unter `pg_advisory_xact_lock`; Idempotenz über Antrags-UUID | Test: Vorgang ohne Journal wird zurückgerollt; Wiederholung erzeugt kein zweites Ereignis |
| Typenverzeichnis mit `nur_information` (Kap. 40) | Tabelle `journal.typ`, alle 120 Typen aus Kap. 06 | siehe offener Punkt unten |
| JOU-02: direkte Änderung erkannt | Superuser umgeht die Trigger, `ppc-verify` meldet den Bruch genau ab dieser `seq` | Test |
| JOU-04: Storno mit Verweis | STORNO und KORREKTUR nur mit `refs_event_id` auf ein vorhandenes Ereignis; Original bleibt | Test |
| „Erweitern, dann aufräumen“, Rückwärtsskript (Kap. 36) | Migrationslauf mit Protokoll `migration.protokoll`, SHA-256 je Datei, Abbruch bei nachträglicher Änderung; Rückwärtsskript nur bei leerem Journal | Tests |
| Testuhr (ADR-16) | `ppc-uhr`, nur vorwärts | Test |
| `ppc-verify` öffentlich nutzbar (Kap. 06 Ebene 4) | CLI `ppc-verify vektoren …` und `ppc-verify kette export.jsonl` | Rückgabewert 0/1/2 |
| CI-Schritte als Skripte unabhängig von GitHub (Woche 1) | `ci/pruefen.sh`, `ci/db-test.sh`, `ci/geheimnisse.sh`, `ci/lieferkette.sh`, `ci/reproduzierbar.sh` | GitHub Actions ruft nur diese auf |
| cargo-deny, Geheimnissuche, eingebettete SBOM, CycloneDX (Kap. 46) | `deny.toml`, gitleaks in der CI, `cargo auditable`, `cargo cyclonedx` | Job `lieferkette` |
| Reproduzierbarer Build | zwei Builds in getrennten Verzeichnissen mit `--remap-path-prefix`, Prüfsummen gleich | Job `reproduzierbar` |
| Transparenzseite Grundgerüst, `security.txt` | `oeffentlich/` | Entwurf |
| Journal-Export für die nächtliche Prüfung (Kap. 06 Ebene 4) (0.1.2) | `ppc-core journal-export` schreibt JSON Lines, `ppc-verify kette` prüft sie | Test und Rauchtest in `ci/db-test.sh`: migrieren, buchen, exportieren, prüfen |
| TLS zur Datenbank mit X25519MLKEM768, klassischer Rückfall nur erlaubt und gezählt (ADR-30, Woche 1) (0.1.1) | `ppc_db::verbindung`: TLS 1.3, zuerst nur X25519MLKEM768, Rückfall auf X25519/P-256 nur mit Schalter, Zähler `rueckfaelle()`; `ppc-core` verbindet über das Netz nur mit TLS | CI-Job `datenbank-pqc` gegen PostgreSQL 18 mit OpenSSL 3.5: Handshake hybrid; lokal gegen PostgreSQL 16: Rückfall gezählt, ohne Schalter abgelehnt; fremde CA abgelehnt |

## Modulwoche 2: Journal-Siegel (Version 0.2.0, 9.12.2026)

| Plan | Umsetzung | Nachweis |
|---|---|---|
| Tagessiegel mit Ed25519 **und** ML-DSA-65, beide müssen gültig sein (Kap. 06 Ebene 3, ADR-14) | `ppc-siegel`: Siegelformat v1 (Bereich, letzter Hash, Merkle-Wurzel der Belege, Vorgänger-Siegel, Schlüssel-ID), signierte Bytes `"PPC-SIEGEL" 0x00 0x01 ‖ RFC-8785-JSON`; Signatur mit AWS-LC | Tests: jede einzelne kaputte Signatur macht das Siegel ungültig |
| Signierdienst `ppc-signer` (Kap. 06): Schlüssel je Zweck, signiert nur erwartete Form, Protokoll | `ppc-signer`: Zwecke journal, seitenmanifest, buerf, release; Journal-Siegel nur mit lückenlosem Anschluss (Nummer, `seq`, Vorgänger-Hash); Protokoll `protokoll.jsonl`; CLI `schluessel-erzeugen` (Datei 0600) und `siegeln` | Tests: Lücke, falscher Vorgänger, Doppel und falscher Zweck werden abgelehnt |
| `ppc-ledger` siegelt, bildet den Merkle-Baum (O-79) | `ppc-ledger siegeln <ordner>`: offener Bereich seit dem letzten Siegel, Merkle-Wurzel über `doc_sha256` (RFC 9162), signieren, ablegen, Datei `seal-NNNNNN.json` für die Veröffentlichung; `siegel-export` | Test und Rauchtest |
| Siegel in der Datenbank, unveränderlich | Migration 0002: `journal.siegel`, nur über `journal.siegel_ablegen()` (Rolle `ppc_ledger`), prüft Anschluss und `letzter_hash`; Schutz-Trigger wie beim Journal | Test: zweites Siegel Nr. 1, Ablage durch `ppc_core` und UPDATE als Superuser scheitern |
| `ppc-verify` prüft Siegel unabhängig, ohne Zugang zum Shop (JOU-05) | `ppc-verify siegel <ordner> <export.jsonl> <schluessel.json>`: Signaturen mit **RustCrypto** (`ed25519-dalek`, `ml-dsa`), also mit anderer Krypto-Umsetzung als der Signierdienst; Folge, Vorgänger, `letzter_hash`, Merkle-Wurzel | Test: veränderter Beleg-Hash und verändertes Siegel fallen auf |
| Nummernkreise (Woche 2) | Schema `beleg`: Kreise AN, AU, RE, GU, LS, MA; `beleg.naechste_nummer(kreis, jahr)` vergibt in der Transaktion des Belegs, Format `RE-2027-00001` | Test: Rollback gibt die Nummer zurück, keine Lücke; neues Jahr beginnt bei 1; direkte Änderung und Löschen verboten |
| Journal-Export mit Beleg-Hashes | `ppc-core journal-export` enthält jetzt `doc_sha256` | Test |

### Ergänzung 0.2.1 (9.12.2026)

| Plan | Umsetzung | Nachweis |
|---|---|---|
| `journal.export` und `journal.admin_aktion`, unveränderlich wie das Journal (Kap. 06) | Migration 0003; Ablage nur über `journal.export_ablegen()` bzw. `journal.admin_aktion_ablegen()` in der Transaktion des Ereignisses; beide prüfen, dass das Ereignis mit passendem Typ existiert | Tests: ohne Ereignis, mit falschem Typ, direktes INSERT durch `ppc_core`, DELETE und TRUNCATE als Superuser scheitern |
| Admin-Stufen 2 bis 4 mit Bestätigung (Kap. 13, Kap. 41 Abschnitt 4, O-82) und IT-Ticket je Admin-Aktion (Kap. 48) | `ppc_db::protokoll::admin_aktion_buchen()`: ADMIN_AKTION mit `ticket_id` im Journal und Zeile mit Stufe, Bestätigung, Grund, IT-Ticket; die Datenbank verlangt bei Stufe 3 Passkey oder Freigabesitzung, bei Stufe 4 die Transaktionsbestätigung | Test: Stufe 3 ohne Bestätigung, Stufe 4 mit Passkey, Stufe 1 und ungültiger Aktionsname scheitern samt Ereignis |
| SIEGEL_VEROEFFENTLICHT hält den Commit fest (Kap. 06 „Öffentliche Siegel“) | `ppc-ledger veroeffentlicht <siegeldatei> <art> <ziel>` (Art `siegel_repo` oder `worm`): prüft, dass die Datei genau das abgelegte Siegel enthält, bucht das Ereignis mit SHA-256 der Datei und legt `journal.export` ab; die Antrags-UUID (v5) hängt nur von Siegel, Art und Ziel ab, ein zweiter Lauf bucht nichts doppelt | Test und Rauchtest |
| Täglicher Lauf (Kap. 06 Ebene 3) | `betrieb/siegel-taeglich.sh` mit `betrieb/systemd/ppc-siegel.{service,timer}` (02:15 Wiener Zeit, `Persistent=true`, gehärtet): siegeln, Commit und Push nach `ppcshop-seal`, erst danach SIEGEL_VEROEFFENTLICHT; holt abgebrochene Läufe nach. Einrichtung: [betrieb-siegel.md](betrieb-siegel.md) | Rauchtest in `ci/db-test.sh` mit lokalem Git-Server, zwei Läufe, danach `ppc-verify siegel` auf den Dateien im Repository |
| Seite `/seal/` (Kap. 06) | `ppc-ledger siegel-seite`: statisches HTML ohne Skripte und fremde Quellen (Liste mit Datum, Bereich, letztem Hash, Siegel-Hash, Link auf die Datei mit beiden Signaturen) | Test (Reihenfolge, Maskierung), Rauchtest |

### Ergänzung 0.3.0 (9.12.2026, Auftrag Wolfgang 22:08)

| Plan | Umsetzung | Nachweis |
|---|---|---|
| Belegnummern 6-stellig | `<Kreis>-<Jahr>-<6 Stellen>`, z. B. `RE-2027-000001` (Migration 0004); über 999999 bricht die Vergabe ab | DB-Test |
| Numerische Zahlungsreferenz | `ppc-beleg`: Kreisbuchstaben als ASCII-Dezimalcodes + Jahr + Nummer, davor 2 Prüfziffern nach ISO 7064 MOD 97-10; Beispiel `9382692027000001`. Gleiche Funktion in SQL. [zahlungsreferenz.md](zahlungsreferenz.md), Shop-FAQ `oeffentlich/faq/` | Tests: jede Einzelziffer- und Nachbarvertauschung erkannt; SQL = Rust; FAQ-Beispiel = Code |
| Qualifizierter Zeitstempel (O-21, V-39) | `ppc-zeitstempel` + `ppc-ledger zeitstempeln`, Migration 0005, `seal-NNNNNN.tsr`; Vertrag [SD-02](schnittstellen/zeitstempel.md) | Tests mit Test-TSA (Fälschungen), `ci/sim-test.sh` gegen `tsa-sim` |
| WORM-Ablage (O-09, V-08) | `ppc-worm` + `ppc-ledger worm-ablegen` (COMPLIANCE, nie überschreiben, Nachkontrolle der Sperre); Vertrag [SD-03](schnittstellen/worm.md) | SigV4-Testvektor, `ci/sim-test.sh` gegen `worm-sim` |
| Signierdienst auf eigener VM (O-32) | `ppc-signer dienst` (Protokoll v1, HMAC je Client, Zweck je Client, idempotent); `ppc-ledger` mit `PPC_SIGNER_URL`; Vertrag [SD-01](schnittstellen/signierdienst.md) | `crates/ppc-signer/tests/netz.rs`, `ci/sim-test.sh` gegen `signier-sim` |

**Offen in Woche 2:**
* Seite unter `www.ppcshop.at/seal/` ausliefern (mit dem ersten sedat-Dienst, Woche 5); `ppcshop-seal` ist angelegt.
* Echte Anbieter: Vertrauensdiensteanbieter (V-39) und EU-Objektspeicher als gesperrte Kopie neben lokalem MinIO (O-09); Signier-VM aufsetzen mit Clevis/Tang (Betrieb).
* Migrationen selbst als ADMIN_AKTION buchen (Kap. 05, Kap. 16).
* Nummernformat mit der Steuerberatung bestätigen.

## Abweichungen und Ergänzungen zum Plan

* Der hybride Handshake braucht **PostgreSQL 18** (`ssl_groups`) mit **OpenSSL 3.5**, wie Kap. 05 es vorsieht. PostgreSQL 16 kann nur eine klassische Kurve (`ssl_ecdh_curve`). Die Journal-Tests laufen in der CI auf 16 und 18; die Rechte- und Schutzblöcke aus Kap. 06 sind damit auf beiden Versionen geprüft.

* `journal.ereignis` hat zusätzlich `schema_version` und `geschaefts_ref`, weil beide im Hash-Vertrag (Kap. 40) stehen, im Tabellenentwurf in Kap. 06 aber fehlten.
* `payload` (jsonb) wird in `journal.buchen()` aus `payload_kanon` abgeleitet, damit beide nie auseinanderlaufen. Ob `payload_kanon` genau kanonisch ist, kann SQL nicht vollständig prüfen; das prüft `ppc-verify`.
* `recorded_at` setzt die Datenbank (`clock_timestamp()`), nicht der Dienst. Für Fristentests mit der Testuhr zählt das fachliche Datum `business_date`.
* Zeit und Datum mit `jiff` statt `chrono`: `chrono` ist laut RustSec seit 2026 nicht mehr gepflegt (RUSTSEC-2026-0543), cargo-deny würde die CI anhalten. Mindestversion Rust 1.88 wegen einer Sicherheitskorrektur in `ctutils` (RUSTSEC-2026-0385).
* Die Tabellen `journal.siegel` (0.2.0), `journal.export` und `journal.admin_aktion` (0.2.1) sind mit Modulwoche 2 gekommen. `journal.admin_aktion` hält die Stufe, die Bestätigung und das IT-Ticket fest; Kap. 48 nennt zusätzlich `aufgabe.admin_aktion` für den Bezug zu offenen Punkten, die kommt mit dem Aufgabenmodul.
* Das fachliche Datum von SIEGEL_VEROEFFENTLICHT ist das UTC-Datum; der Timer läuft um 02:15 Wiener Zeit, damit ist es derselbe Tag.

## Offen in Stufe 0

| Modulwoche | Inhalt |
|---|---|
| 1 (Rest) | `sedat-kern` einbinden mit dem ersten Dienst (Befund und Lücken: [sedat-kern.md](sedat-kern.md)); **später laut Wolfgang 9.12.2026:** Let's Encrypt DNS-01, Staging; außerdem Bereitschaftsknoten D2, Auslieferung mit Versionsverzeichnissen, `ppc-probe`, Rauchtest mit Simulatoren aus ShopTest, SLSA-Herkunft und signiertes Release-Manifest, Test Windows-TLS (O-13) |
| 2 | Rest siehe „Offen in Woche 2“ oben |
| 3 | Belege: **gebaut in 0.8.0** ([belege.md](belege.md): `ppc-docgen` mit Typst, PDF/A-3b, ebInterface 6.1 und Factur-X eingebettet, Peppol-UBL, Migration 0009, Auslegungen am 16.12.2026 bestätigt); offen Versand per Mail (M-Con), Peppol-Zugangspunkt, steuerfreie Umsätze (Kategorie E) |
| 4 | Katalog, Import, Preis: **Kern in 0.5.0** ([katalog-preis.md](katalog-preis.md)); **Kompatibilität, Läger, Verfügbarkeit K-07, offene Punkte in 0.6.0** ([lager-kompat.md](lager-kompat.md)); offen Abruf über HTTPS/SFTP (wartet auf Zugangsdaten der Distributoren), weitere Formate, Lieferzeit-Historie |
| 5 | Admin-API, Admin-MCP, Passkeys: **Kern in 0.7.0** ([admin-api.md](admin-api.md): Passkey-Anmeldung, vier Admin-Stufen, Sitzungen, Vorgänge der Stufe 4, nur Büronetz); Auslegungen A-ADM-01 bis A-ADM-07 am 16.12.2026 bestätigt; Datenmodell für Kunden und Aufträge auf Rechnung mit AP-5 ([kunden-auftraege.md](kunden-auftraege.md)); offen Fachendpunkte (AP-6), Admin-MCP, TLS vor dem Dienst, MDS3-Prüfung |
| 6 | `ppc-buerf`, `ppc-bank`, Testimport bei der Steuerberatung |

**Bestätigt von Wolfgang Preier am 9.12.2026:** Im Typenverzeichnis sind 21 Typen als `nur_information` markiert (z. B. MAIL_ZUGESTELLT, SIEGEL_VEROEFFENTLICHT, BEWERTUNG_ABGEGEBEN, AUFGABE_ANGELEGT). Alle Typen, die Bestände, Forderungen oder Guthaben ändern, stehen auf `false`; bei ihnen verweigert eine ältere Programmversion den Start (Kap. 40). Liste: `SELECT name FROM journal.typ WHERE nur_information`.

Co-Autor: OpenAI Codex
