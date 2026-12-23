> English version · [German source](../../docs/stufe-0.md)

# Stage 0: state of the implementation

[AP-10 and CSV templates](ap10.md) · Co-author: OpenAI Codex

Current version 0.8.33 · [Acceptance tasks](abnahme.md) · [Languages](sprachen.md) · State per module week: section "Open in stage 0" below and ShopPlan ch. 17 "Stand der Umsetzung"

Historical starting point 0.3.0 (module week 1 without staging and Let's Encrypt; module week 2 seals, number series with 6 digits and payment reference, exports, admin actions, daily run, page /seal/, timestamps, WORM and signing service over the network against simulators; real providers open).

Reference: ShopPlan 1.0.40 (tables of weeks 1 and 2 according to plan 1.0.20), ch. 17 (stage 0 "Foundation and internal order processing", module weeks 1 to 6), ch. 06 (journal), ch. 36 (release and rollback), ch. 40 (hash contract), ch. 46 (supply chain).

Acceptance criteria of stage 0 according to ch. 17: hash vectors passed; test import at the tax adviser without errors; switch to D2 and recovery from D3 practised once each; deletion register replayed (DSG-05).

## Module week 1 (versions 0.1.0 to 0.1.2, 9.12.2026)

| Plan | Implementation | Evidence |
|---|---|---|
| Hash contract event version 1 (ch. 40) | `ppc_journal::hash`, SQL function `journal.hash_v1`, own implementation in `ppc-verify` | all three pass `journal/vektoren-v1.json` (20 events) |
| Test file `journal/vektoren-v1.json` (ch. 40) | 20 events as a chain; special cases of canonicalisation (key order according to UTF-16, control characters, emoji, umlauts in the business reference, number 2^53−1, unknown type with schema version 7) | Tests in `ppc-journal`, `ppc-verify`, `ppc-db` |
| Canonical JSON RFC 8785, no floating point numbers (ch. 40) | `ppc_journal::kanon`; rejects floating point numbers and numbers beyond ±(2^53−1) | Example from RFC 8785 3.2.3 as a test |
| Merkle tree as in RFC 9162 (ch. 40) | `ppc_journal::merkle` (root, inclusion proof, verification) | Proofs for tree sizes 1 to 17 |
| Roles, schemas, event table, protection triggers, DDL and DROP lock (ch. 06 level 1) | `migrationen/0001_journal.sql` | JOU-01: application roles may not change anything; even the superuser fails at the trigger; DDL only in a migration |
| Write path `journal.buchen()` in the same transaction (O-79) | `SECURITY DEFINER`, owner `ppc_ledger`, `ppc_core` only `EXECUTE`; `seq` under `pg_advisory_xact_lock`; idempotency through the request UUID | Test: an operation without a journal entry is rolled back; repetition creates no second event |
| Type directory with `nur_information` (ch. 40) | Table `journal.typ`, all 120 types from ch. 06 | see open item below |
| JOU-02: direct change detected | The superuser bypasses the triggers, `ppc-verify` reports the break exactly from this `seq` | Test |
| JOU-04: cancellation with reference | STORNO and KORREKTUR only with `refs_event_id` to an existing event; the original stays | Test |
| "Extend, then clean up", reverse script (ch. 36) | Migration run with log `migration.protokoll`, SHA-256 per file, stops if a file was changed afterwards; reverse script only with an empty journal | Tests |
| Test clock (ADR-16) | `ppc-uhr`, only forward | Test |
| `ppc-verify` usable by the public (ch. 06 level 4) | CLI `ppc-verify vektoren …` and `ppc-verify kette export.jsonl` | Return value 0/1/2 |
| CI steps as scripts independent of GitHub (week 1) | `ci/pruefen.sh`, `ci/db-test.sh`, `ci/geheimnisse.sh`, `ci/lieferkette.sh`, `ci/reproduzierbar.sh` | GitHub Actions only calls these |
| cargo-deny, secret scan, embedded SBOM, CycloneDX (ch. 46) | `deny.toml`, gitleaks in the CI, `cargo auditable`, `cargo cyclonedx` | Job `lieferkette` |
| Reproducible build | two builds in separate directories with `--remap-path-prefix`, equal checksums | Job `reproduzierbar` |
| Basic framework of the transparency page, `security.txt` | `oeffentlich/` | Draft |
| Journal export for the nightly check (ch. 06 level 4) (0.1.2) | `ppc-core journal-export` writes JSON Lines, `ppc-verify kette` checks them | Test and smoke test in `ci/db-test.sh`: migrate, record, export, verify |
| TLS to the database with X25519MLKEM768, classical fallback only if allowed and counted (ADR-30, week 1) (0.1.1) | `ppc_db::verbindung`: TLS 1.3, first only X25519MLKEM768, fallback to X25519/P-256 only with a switch, counter `rueckfaelle()`; `ppc-core` connects over the network only with TLS | CI job `datenbank-pqc` against PostgreSQL 18 with OpenSSL 3.5: hybrid handshake; locally against PostgreSQL 16: fallback counted, rejected without the switch; foreign CA rejected |

## Module week 2: journal seals (version 0.2.0, 9.12.2026)

| Plan | Implementation | Evidence |
|---|---|---|
| Daily seal with Ed25519 **and** ML-DSA-65, both must be valid (ch. 06 level 3, ADR-14) | `ppc-siegel`: seal format v1 (range, last hash, Merkle root of the documents, previous seal, key ID), signed bytes `"PPC-SIEGEL" 0x00 0x01 ‖ RFC-8785-JSON`; signature with AWS-LC | Tests: any single broken signature makes the seal invalid |
| Signing service `ppc-signer` (ch. 06): key per purpose, signs only the expected form, log | `ppc-signer`: purposes journal, seitenmanifest, buerf, release; journal seals only if they follow without a gap (number, `seq`, previous hash); log `protokoll.jsonl`; CLI `schluessel-erzeugen` (file 0600) and `siegeln` | Tests: gap, wrong predecessor, duplicate and wrong purpose are rejected |
| `ppc-ledger` seals and builds the Merkle tree (O-79) | `ppc-ledger siegeln <ordner>`: open range since the last seal, Merkle root over `doc_sha256` (RFC 9162), sign, store, file `seal-NNNNNN.json` for publication; `siegel-export` | Test and smoke test |
| Seals in the database, immutable | Migration 0002: `journal.siegel`, only through `journal.siegel_ablegen()` (role `ppc_ledger`), checks continuity and `letzter_hash`; protection triggers as for the journal | Test: a second seal no. 1, storing as `ppc_core` and UPDATE as superuser fail |
| `ppc-verify` verifies seals independently, without access to the shop (JOU-05) | `ppc-verify siegel <ordner> <export.jsonl> <schluessel.json>`: signatures with **RustCrypto** (`ed25519-dalek`, `ml-dsa`), that is with a different crypto implementation from the signing service; sequence, predecessor, `letzter_hash`, Merkle root | Test: a changed document hash and a changed seal are detected |
| Number series (week 2) | Schema `beleg`: series AN, AU, RE, GU, LS, MA; `beleg.naechste_nummer(kreis, jahr)` assigns within the transaction of the document, format `RE-2027-00001` | Test: rollback returns the number, no gap; a new year starts at 1; direct change and deletion are forbidden |
| Journal export with document hashes | `ppc-core journal-export` now contains `doc_sha256` | Test |

### Addition 0.2.1 (9.12.2026)

| Plan | Implementation | Evidence |
|---|---|---|
| `journal.export` and `journal.admin_aktion`, immutable like the journal (ch. 06) | Migration 0003; storing only through `journal.export_ablegen()` and `journal.admin_aktion_ablegen()` in the transaction of the event; both check that the event exists with the matching type | Tests: without an event, with the wrong type, direct INSERT by `ppc_core`, DELETE and TRUNCATE as superuser fail |
| Admin levels 2 to 4 with confirmation (ch. 13, ch. 41 section 4, O-82) and an IT ticket per admin action (ch. 48) | `ppc_db::protokoll::admin_aktion_buchen()`: ADMIN_AKTION with `ticket_id` in the journal and a row with level, confirmation, reason, IT ticket; the database requires a passkey or approval session for level 3 and the transaction confirmation for level 4 | Test: level 3 without confirmation, level 4 with a passkey, level 1 and an invalid action name fail together with the event |
| SIEGEL_VEROEFFENTLICHT records the commit (ch. 06 "Public seals") | `ppc-ledger veroeffentlicht <siegeldatei> <art> <ziel>` (type `siegel_repo` or `worm`): checks that the file contains exactly the stored seal, records the event with the SHA-256 of the file and stores `journal.export`; the request UUID (v5) depends only on seal, type and target, so a second run records nothing twice | Test and smoke test |
| Daily run (ch. 06 level 3) | `betrieb/siegel-taeglich.sh` with `betrieb/systemd/ppc-siegel.{service,timer}` (02:15 Vienna time, `Persistent=true`, hardened): seal, commit and push to `ppcshop-seal`, only then SIEGEL_VEROEFFENTLICHT; catches up on interrupted runs. Setup: [betrieb-siegel.md](betrieb-siegel.md) | Smoke test in `ci/db-test.sh` with a local Git server, two runs, then `ppc-verify siegel` on the files in the repository |
| Page `/seal/` (ch. 06) | `ppc-ledger siegel-seite`: static HTML without scripts or third-party sources (list with date, range, last hash, seal hash, link to the file with both signatures) | Test (order, escaping), smoke test |

### Addition 0.3.0 (9.12.2026, assignment by Wolfgang 22:08)

| Plan | Implementation | Evidence |
|---|---|---|
| 6-digit document numbers | `<Kreis>-<Jahr>-<6 Stellen>` (series, year, 6 digits), e.g. `RE-2027-000001` (migration 0004); above 999999 the assignment stops | DB test |
| Numeric payment reference | `ppc-beleg`: series letters as decimal ASCII codes + year + number, preceded by 2 check digits according to ISO 7064 MOD 97-10; example `9382692027000001`. The same function in SQL. [zahlungsreferenz.md](zahlungsreferenz.md), shop FAQ `oeffentlich/faq/` | Tests: every single-digit error and every swap of neighbours detected; SQL = Rust; FAQ example = code |
| Qualified timestamp (O-21, V-39) | `ppc-zeitstempel` + `ppc-ledger zeitstempeln`, migration 0005, `seal-NNNNNN.tsr`; contract [SD-02](schnittstellen/zeitstempel.md) | Tests with a test TSA (forgeries), `ci/sim-test.sh` against `tsa-sim` |
| WORM storage (O-09, V-08) | `ppc-worm` + `ppc-ledger worm-ablegen` (COMPLIANCE, never overwrite, lock checked afterwards); contract [SD-03](schnittstellen/worm.md) | SigV4 test vector, `ci/sim-test.sh` against `worm-sim` |
| Signing service on its own VM (O-32) | `ppc-signer dienst` (protocol v1, HMAC per client, purpose per client, idempotent); `ppc-ledger` with `PPC_SIGNER_URL`; contract [SD-01](schnittstellen/signierdienst.md) | `crates/ppc-signer/tests/netz.rs`, `ci/sim-test.sh` against `signier-sim` |

**Open in week 2:**
* Serve the page at `www.ppcshop.at/seal/` (with the first sedat service, week 5); `ppcshop-seal` has been created.
* Real providers: trust service provider (V-39) and EU object storage as a locked copy next to local MinIO (O-09); set up the signing VM with Clevis/Tang (operation).
* Record migrations themselves as ADMIN_AKTION (ch. 05, ch. 16).
* Confirm the number format with the tax adviser.

## Deviations from and additions to the plan

* The hybrid handshake needs **PostgreSQL 18** (`ssl_groups`) with **OpenSSL 3.5**, as provided for in ch. 05. PostgreSQL 16 supports only one classical curve (`ssl_ecdh_curve`). The journal tests run in the CI on 16 and 18, so the permission and protection blocks from ch. 06 are checked on both versions.

* `journal.ereignis` additionally has `schema_version` and `geschaefts_ref`, because both are in the hash contract (ch. 40) but were missing in the table draft in ch. 06.
* `payload` (jsonb) is derived from `payload_kanon` in `journal.buchen()` so that the two never diverge. SQL cannot fully check whether `payload_kanon` is exactly canonical; `ppc-verify` checks this.
* `recorded_at` is set by the database (`clock_timestamp()`), not by the service. For tests of time limits with the test clock, the business date `business_date` counts.
* Time and date with `jiff` instead of `chrono`: according to RustSec, `chrono` has not been maintained since 2026 (RUSTSEC-2026-0543), and cargo-deny would stop the CI. Minimum version Rust 1.88 because of a security fix in `ctutils` (RUSTSEC-2026-0385).
* The tables `journal.siegel` (0.2.0), `journal.export` and `journal.admin_aktion` (0.2.1) came with module week 2. `journal.admin_aktion` records the level, the confirmation and the IT ticket; ch. 48 additionally names `aufgabe.admin_aktion` for the link to open items, which comes with the task module.
* The business date of SIEGEL_VEROEFFENTLICHT is the UTC date; the timer runs at 02:15 Vienna time, so it is the same day.

## Open in stage 0

| Module week | Contents |
|---|---|
| 1 (rest) | Include `sedat-kern` with the first service (findings and gaps: [sedat-kern.md](sedat-kern.md)); **later according to Wolfgang, 9.12.2026:** Let's Encrypt DNS-01, staging; also standby node D2, delivery with version directories, `ppc-probe`, smoke test with simulators from ShopTest, SLSA provenance and signed release manifest, Windows TLS test (O-13) |
| 2 | Rest: see "Open in week 2" above |
| 3 | Documents: **built in 0.8.0** ([belege.md](belege.md): `ppc-docgen` with Typst, PDF/A-3b, ebInterface 6.1 and Factur-X embedded, Peppol UBL, migration 0009, interpretations confirmed on 16.12.2026); open: delivery by mail (M-Con), Peppol access point, exempt sales (category E) |
| 4 | Catalogue, import, prices: **core in 0.5.0** ([katalog-preis.md](katalog-preis.md)); **compatibility, warehouses, availability K-07, open items in 0.6.0** ([lager-kompat.md](lager-kompat.md)); open: fetching over HTTPS/SFTP (waiting for the access data of the distributors), further formats, delivery time history |
| 5 | Admin API, admin MCP, passkeys: **core in 0.7.0** ([admin-api.md](admin-api.md): passkey sign-in, four admin levels, sessions, level 4 operations, office network only); interpretations A-ADM-01 to A-ADM-07 confirmed on 16.12.2026; data model for customers and orders on invoice with AP-5 ([kunden-auftraege.md](kunden-auftraege.md)); open: business endpoints (AP-6), admin MCP, TLS in front of the service, MDS3 check |
| 6 | `ppc-buerf`, `ppc-bank`, test import at the tax adviser |

**Confirmed by Wolfgang Preier on 9.12.2026:** in the type directory, 21 types are marked `nur_information` (information only; e.g. MAIL_ZUGESTELLT, SIEGEL_VEROEFFENTLICHT, BEWERTUNG_ABGEGEBEN, AUFGABE_ANGELEGT). All types that change stock, receivables or credit balances are set to `false`; for these, an older program version refuses to start (ch. 40). List: `SELECT name FROM journal.typ WHERE nur_information`.

Co-author: OpenAI Codex
