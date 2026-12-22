> English machine translation for review · Co-author OpenAI Codex · [German source](../../docs/stufe-0.md)

# Stage 0: State of implementation

[AP-10 and CSV templates](ap10.md) · Co-author: OpenAI Codex

Current version 0.8.29 · [Acceptance checks](abnahme.md) · [Languages](sprachen.md) · Status per module week: Section "Open in level 0-down and ShopPlan chap. 17 "Stand of implementation"

Historical starting point 0.3.0 (Module week 1 without staging and Let's Encrypt; Module week 2 seals, number circles with 6 digits and payment reference, exports, admin actions, daily run, page / seal/, time stamp, WORLD and sign service on the net against simulators; real providers open).

Reference: ShopPlan 1.0.40 (Tables of Weeks 1 and 2 according to Plan 1.0.20), chap. 17 (Level 0 "Fundament and internal order processing", module weeks 1 to 6), chap. 06 (Journal), chap. 36 (Release and relapse), chap. 40 (Hash contract), chap. 46 (Delivery chain).

Level 0 acceptance criteria according to chapter 17: Hash vectors passed; test import error-free during tax consulting; switch to D2 and restore from D3 once practiced; delete register replayed (DSG-05).

## Module week 1 (versions 0.1.0 to 0.1.2, 9.12.2026)

| Plan | Transposition | Proof |
|---|---|---|
| Hash Contract Event Version 1 (Ch. 40) | `ppc_journal::hash`, SQL function `journal.hash_v1`, own implementation in `ppc-verify` | all three exist `journal/vektoren-v1.json` (20 events) |
| Test File `journal/vektoren-v1.json` (Kap. 40) | 20 events as a chain; special cases of canonization (key order according to UTF-16, control characters, Emoji, umlauts in the business reference, number 2^53−1, unknown type with schema version 7) | Tests in `ppc-journal`, `ppc-verify`, `ppc-db` |
| Canonic JSON RFC 8785, no floating point numbers (Ch. 40) | `ppc_journal::kanon`; rejects floating point numbers and numbers over ±(2^53−1) | Example from RFC 8785 3.2.3 as test |
| Merkle tree such as RFC 9162 (Ch. 40) | `ppc_journal::merkle` (root, proof of inclusion, test) | Evidence of tree sizes 1 to 17 |
| Roles, schemas, event table, protection triggers, DDL and DROP lock (Ch. 06 Level 1) | `migrationen/0001_journal.sql` | JOU-01: Use roles must not change; the superuser also fails on the trigger; DDL only in migration |
| Writing path `journal.buchen()` in the same transaction (O-79) | `SECURITY DEFINER`, owner `ppc_ledger`, `ppc_core` only `EXECUTE`; `seq` under `pg_advisory_xact_lock`; Idempotency on application UUID | Test: Unjournaled process is rolled back; repetition does not create a second event |
| Type directory with `nur_information` (Kap. 40) | Table `journal.typ`All 120 guys from chap. 06 | see open point below |
| JOU-02: direct change detected | Superuser bypasses the triggers, `ppc-verify` reports the break exactly from this `seq` | Test |
| JOU-04: Cancellation with reference | STORNO and CORRECTUR only with `refs_event_id` on an existing event; original remains | Test |
| "Extend, then clean up, reverse script (Ch. 36) | Migration with protocol `migration.protokoll`, SHA-256 per file, cancellation if changed afterwards; reverse script only with empty journal | Tests |
| Test clock (ADR-16) | `ppc-uhr`, just forward | Test |
| `ppc-verify` Public use (Ch. 06 Level 4) | CLI `ppc-verify vektoren …` and `ppc-verify kette export.jsonl` | Return value 0/1/2 |
| CI steps as scripts independent of GitHub (week 1) | `ci/pruefen.sh`, `ci/db-test.sh`, `ci/geheimnisse.sh`, `ci/lieferkette.sh`, `ci/reproduzierbar.sh` | GitHub Actions calls only this one |
| cargo-deny, mystery search, embedded SBOM, CycloneDX (Ch. 46) | `deny.toml`, gitleaks in CI, `cargo auditable`, `cargo cyclonedx` | Job `lieferkette` |
| Reproducible build | two builds in separate directories with `--remap-path-prefix`, checksum equal | Job `reproduzierbar` |
| transparency side basic framework, `security.txt` | `oeffentlich/` | Draft |
| Journal export for the night test (Ch. 06 Level 4) (0.1.2) | `ppc-core journal-export` writes JSON Lines, `ppc-verify kette` examine it | Test and smoke test in `ci/db-test.sh`: migrate, book, export, check |
| TLS to the database with X25519MLKEM768, classic relapse allowed and counted only (ADR-30, week 1) (0.1.1) | `ppc_db::verbindung`: TLS 1.3, first only X25519MLKEM768, relapse to X25519/P-256 only with switch, counter `rueckfaelle()`; `ppc-core` connects via the network only with TLS | CI-Job `datenbank-pqc` against PostgreSQL 18 with OpenSSL 3.5: Handshake hybrid; local against PostgreSQL 16: relapse counted, no switch rejected; foreign CA rejected |

## Module week 2: Journal seal (version 0.2.2, 9.12.2026)

| Plan | Transposition | Proof |
|---|---|---|
| Daily seal with Ed25519 **and** ML-DSA-65, both must be valid (Ch. 06 Level 3, ADR-14) | `ppc-siegel`: Seal format v1 (area, last hash, Merkle root of the documents, predecessor seal, key ID), signed bytes `"PPC-SIEGEL" 0x00 0x01 ‖ RFC-8785-JSON`; Signature with AWS-LC | Tests: every single broken signature invalidates the seal |
| Signing Service `ppc-signer` (Ch. 06): Keys per purpose, signed only expected form, protocol | `ppc-signer`: purpose journal, pagemanifest, buerf, release; journal seal only with complete connection (number, `seq`, predecessor hash); protocol `protokoll.jsonl`; CLI `schluessel-erzeugen` (file 0600) and `siegeln` | Tests: Vulnerability, false predecessor, double and wrong purpose are rejected |
| `ppc-ledger` The tree forms the Merkle tree (O-79) | `ppc-ledger siegeln <ordner>`: open area since the last seal, Merkle root over `doc_sha256` (RFC 9162), sign, drop, file `siegel-NNNNNN.json` for publication; `siegel-export` | Test and smoke test |
| Seal in the database, unchangeable | Migration 0002: `journal.siegel`, only over `journal.siegel_ablegen()` (Role `ppc_ledger`), checks connection and `letzter_hash`; Protection triggers like the Journal | Test: second seal No. 1, storage by `ppc_core` and UPDATE as superuser fail |
| `ppc-verify` independently checks seal, without access to the shop (JOU-05) | `ppc-verify siegel <ordner> <export.jsonl> <schluessel.json>`: Signatures with **RustCrypto** (`ed25519-dalek`, `ml-dsa`), with other crypto-implementation than the signing service; episode, predecessor, `letzter_hash`, Merkle root | Test: modified document hash and modified seal are noticeable |
| Number circles (week 2) | Scheme `beleg`: Circles AN, AU, RE, GU, LS, MA; `beleg.naechste_nummer(kreis, jahr)` awarded in the transaction of the document, format `RE-2027-00001` | Test: Rollback returns the number, no gap; new year starts at 1; direct change and deletion prohibited |
| Journal export with receipt hashes | `ppc-core journal-export` contains now `doc_sha256` | Test |

### Addition 0.2.1 (9.12.2026)

| Plan | Transposition | Proof |
|---|---|---|
| `journal.export` and `journal.admin_aktion`, unchangeable as the Journal (Ch. 06) | Migration 0003; storage only over `journal.export_ablegen()` ==References== `journal.admin_aktion_ablegen()` in the transaction of the event; both verify that the event with the appropriate type exists | Tests: without event, with wrong type, direct INSERT by `ppc_core`, DELETE and TRUNCATE as superuser fail |
| Admin levels 2 to 4 with confirmation (Ch. 13, chap. 41 section 4, O-82) and IT ticket per admin action (Ch. 48) | `ppc_db::protokoll::admin_aktion_buchen()`: ADMIN_ACTION with `ticket_id` in the journal and line with level, confirmation, reason, IT ticket; the database requires the transaction confirmation at level 3 passkey or release session, at level 4 | Test: Level 3 without confirmation, level 4 with passkey, level 1 and invalid action name fail including event |
| SEEL_RELECT holds the commit (Ch. 06 "Public Seals") | `ppc-ledger veroeffentlicht <siegeldatei> <art> <ziel>` (Art `siegel_repo` or `worm`): Checks that the file contains exactly the stored seal, books the event with SHA-256 of the file and sets `journal.export` The application UUID (v5) depends only on seal, type and destination, a second run does not book twice | Test and smoke test |
| Daily run (Ch. 06 Level 3) | `betrieb/siegel-taeglich.sh` with `betrieb/systemd/ppc-siegel.{service,timer}` (02:15 Viennese time, `Persistent=true`, hardened): seal, commit and push after `ppcshop-siegel`, only after SIEGEL_REVENUELIGHT; re-trace broken runs. Device: [operational seal.md](betrieb-siegel.md) | Smoke test in `ci/db-test.sh` with local Git server, two runs, after that `ppc-verify siegel` on the files in the repository |
| Page `/siegel/` (Kap. 06) | `ppc-ledger siegel-seite`: static HTML without scripts and foreign sources (list with date, area, last hash, seal hash, link to the file with both signatures) | Test (order, masking), smoke test |

### Supplement 0.3.0 (9.12.2026, order Wolfgang 22:08)

| Plan | Transposition | Proof |
|---|---|---|
| Numbers of documents 6 digits | `<Kreis>-<Jahr>-<6 Stellen>`, z. B. `RE-2027-000001` (Migration 0004); over 999999 cancels the award | DB test |
| Numerical Payment Reference | `ppc-beleg`: circle letters as ASCII decimal codes + year + number, before 2 test digits according to ISO 7064 MOD 97-10; example `9382692027000001`. Same function in SQL. [Payment Reference.md](zahlungsreferenz.md), Shop FAQ `oeffentlich/faq/` | Tests: every single digit and neighbor exchange detected; SQL = Rust; FAQ example = Code |
| Qualified time stamp (O-21, V-39) | `ppc-zeitstempel` + `ppc-ledger zeitstempeln`, migration 0005, `siegel-NNNNNN.tsr`; Treaty [SD-02](schnittstellen/zeitstempel.md) | Tests with test TSA (forged), `ci/sim-test.sh` against `tsa-sim` |
| WORK Store (O-09, V-08) | `ppc-worm` + `ppc-ledger worm-ablegen` (COMPLIANCE, never overwrite, post-check of the lock); contract [SD-03](schnittstellen/worm.md) | SigV4 test vector, `ci/sim-test.sh` against `worm-sim` |
| Signing service on own VM (O-32) | `ppc-signer dienst` (Protocol v1, HMAC per client, purpose per client, idempotent); `ppc-ledger` with `PPC_SIGNER_URL`; Contract [SD-01](schnittstellen/signierdienst.md) | `crates/ppc-signer/tests/netz.rs`, `ci/sim-test.sh` against `signier-sim` |

**Open at week 2:**
* Page `www.ppcshop.at/siegel/` deliver (with the first sedat service, week 5); `ppcshop-siegel` is set.
* Real providers: Trust service providers (V-39) and EU object storage as blocked copy next to local MinIO (O-09); set up signer VM with Clevis/Tang (operation).
* Book migrations as ADMIN_ACTION (Ch. 05, chap. 16).
* Confirm number format with the tax advice.

## Deviations and additions to the plan

* The hybrid handshake needs **PostgreSQL 18** (`ssl_groups`) with **OpenSSL 3.5**As indicated in Chapter 05. PostgreSQL 16 can only be a classic curve (`ssl_ecdh_curve`). The journal tests run in CI on 16 and 18; the rights and protection blocks from chapter 06 are thus tested on both versions.

* `journal.ereignis` has additional `schema_version` and `geschaefts_ref`The two are in the Hash Treaty (Ch. 40), but they were missing in the draft table in chap. 06.
* `payload` (jsonb) is to be `journal.buchen()` from `payload_kanon` In order to keep them from ever falling apart. Ob `payload_kanon` exactly canonical, SQL cannot fully check; this checks `ppc-verify`.
* `recorded_at` sets the database (`clock_timestamp()`), not the service. The technical date counts for time-limit tests with the test clock `business_date`.
* Time and date with `jiff` for `chrono`: `chrono` According to RustSec, since 2026, the CI has not been maintained (RUSTSEC-2026-0543), and cargo-deny would stop. Minimum version Rust 1.88 due to a security correction in `ctutils` (RUSTSEC-2026-0385).
* Tables `journal.siegel` (0.2.0), `journal.export` and `journal.admin_aktion` (0.2.1) came with module week 2. `journal.admin_aktion` holds the level, confirmation and IT ticket; chapter 48 also mentions `aufgabe.admin_aktion` for the reference to open points that comes with the task module.
* The technical date of SIEGEL_RELECT is the UTC date; the timer runs at 02:15 Vienna time, so it is the same day.

## Open in level 0

| Module Week | Contents |
|---|---|
| 1 (rest) | `sedat-kern` include with the first service (found and gaps: [sedat-kern.md](sedat-kern.md)); **later according to Wolfgang 9.12.2026:** Let's Encrypt DNS-01, Staging; also standby node D2, delivery with version directories, `ppc-probe`, Smoke test with simulators from ShopTest, SLSA origin and signed release manifest, Test Windows-TLS (O-13) |
| 2 | Rest see "Open in week 2" above |
| 3 | Evidence: **built in 0.8.0** ([bebeschreib.md](belege.md): `ppc-docgen` embedded with Typest, PDF/A-3b, ebInterface 6.1 and Factur-X, Peppol-UBL, migration 0009, interpretations confirmed on 16.12.2026); open mail (M-Con), Peppol access point, tax-free sales (category E) |
| 4 | Catalogue, import, price: **Core in 0.5.0** ([catalogue-price.md)](katalog-preis.md)); **Compatibility, carriers, availability K-07, open points in 0.6.0** ([lager-compat.md)](lager-kompat.md); open call via HTTPS/SFTP (waits for login data of the distributors), further formats, delivery time history |
| 5 | Admin API, Admin MCP, Passkeys: **Core in 0.7.0** ([admin-api.md)](admin-api.md): Passkey registration, four admin levels, meetings, stage 4, office network only); interpretations A-ADM-01 to A-ADM-07 confirmed on 16.12.2026; open technical endpoints (AP-6), admin MCP, TLS before the service, MDS3 examination |
| 6 | `ppc-buerf`, `ppc-bank`, Test import at tax consultancy |

**Confirmed by Wolfgang Preier on 9.12.2026:** In the type directory 21 types are considered as `nur_information` ==References== B. MAIL_ZUGESTELLT, SIEGEL_VEROEFFENTLICHT, BEWERTUNG_ABGEGEBEN, AUFGABE_ANGELEGT). All types that change stocks, receivables or balances are subject to: `false`; in them, an older version of the program refuses to start (Ch. 40). List: `SELECT name FROM journal.typ WHERE nur_information`.

Co-author: OpenAI Codex
