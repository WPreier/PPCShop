> English version · [German source](../README.md)

# PPCShop

[AP-11 · Background jobs](docs/ap11.md)

[AP-12 · M-Con discard test](docs/ap12.md)

[Deutsch](../README.md) · [server console](docs/console.md) · [Languages](docs/sprachen.md)

[AP-10 and CSV templates](docs/ap10.md) · Co-author: OpenAI Codex

PPC web shop, built according to ShopPlan.

Planning and specification: repository [ShopPlan](https://github.com/wpreier/shopplan) (this code follows plan 1.0.45, [acceptance tasks](docs/abnahme.md)).
Simulators for bank and parcel service: repository [ShopTest](https://github.com/wpreier/shoptest).

## Status

**Version 0.8.35. Module week 3 covers the document core ([documents](docs/belege.md)). Stage 0 "Foundation and internal order processing": module week 1 (without staging and Let's Encrypt) and module week 2 (seals, number series with payment reference, exports, admin actions, daily run, page `/seal/`, timestamps, WORM and signing service; real providers still open, tested against the ShopTest simulators). In addition the connection of CRADiPa (`ppc-cradipa`, contract SD-04 to SD-09, tested against the real CRADiPa) and module week 4, catalogue and prices (products with up to 10 images and one 3D view, distributor price lists, pricing, protection rules, approval) with compatibility check, warehouses, availability K-07 and the page "Offene Punkte" (open items). From module week 5 the core of the admin API (`ppc-admin`: passkeys, four admin levels, sessions, office network only) and the connection to the IT ticket system ([ticket system](docs/schnittstellen/ticketsystem.md), tested against the simulator).**
What exactly is implemented and what is still missing: [docs/stufe-0.md](docs/stufe-0.md). Findings on `sedat-kern`: [docs/sedat-kern.md](docs/sedat-kern.md). Daily seal run: [docs/betrieb-siegel.md](docs/betrieb-siegel.md). Catalogue and prices: [docs/katalog-preis.md](docs/katalog-preis.md). Warehouses, compatibility, open items: [docs/lager-kompat.md](docs/lager-kompat.md). Admin API: [docs/admin-api.md](docs/admin-api.md). Customers and orders on invoice: [docs/kunden-auftraege.md](docs/kunden-auftraege.md).

| Crate | Path | Purpose |
|---|---|---|
| `ppc-uhr` | `crates/ppc-uhr` | System clock and a test clock that only runs forward (ADR-16) |
| `ppc-journal` | `crates/ppc-journal` | Hash contract v1, canonical JSON (RFC 8785), chain verification, Merkle tree (RFC 9162) |
| `ppc-verify` | `crates/ppc-verify` | independent verification program for journal and seals, **written separately**, without a dependency on `ppc-journal`, signature verification with RustCrypto |
| `ppc-db` | `crates/ppc-db` | Migration run with log, checksum and reverse script; recording through `journal.buchen()`; journal export; exports and admin actions (levels, IT ticket); TLS 1.3 with X25519MLKEM768 to the database, counted fallback |
| `ppc-core` | `crates/ppc-core` | Core service; at present `migrieren`, `zuruecknehmen`, `journal-export`, `preise-berechnen`, `preisfristen`, `bestellungen-ablaufen`, `beleg-erzeugen`, `belege-archivieren` |
| `ppc-siegel` | `crates/ppc-siegel` | Seal format v1, key pairs per purpose, signature Ed25519 + ML-DSA-65 (AWS-LC) |
| `ppc-signer` | `crates/ppc-signer` | Signing service: signs only seals that follow without a gap, log; CLI for keys and seals |
| `ppc-ledger` | `crates/ppc-ledger` | seals the journal (Merkle root of the documents), stores seals, writes `seal-NNNNNN.json` and the page `/seal/`, fetches timestamps, stores to WORM, records SIEGEL_VEROEFFENTLICHT |
| `ppc-beleg` | `crates/ppc-beleg` | Document numbers and numeric payment reference (MOD 97-10) |
| `ppc-netz` | `crates/ppc-netz` | shared HTTP client (rustls with AWS-LC) |
| `ppc-zeitstempel` | `crates/ppc-zeitstempel` | Fetch and verify RFC 3161 timestamps |
| `ppc-worm` | `crates/ppc-worm` | WORM storage through S3 Object Lock (SigV4) |
| `ppc-cradipa` | `crates/ppc-cradipa` | Connection of CRADiPa (CCE v0.1, HMAC v1, fallback, catalogue API), contract `docs/schnittstellen/cradipa.md` |
| `ppc-preis` | `crates/ppc-preis` | Price calculation with integers: pricing, rounding, order of discounts, volume prices, 30-day lowest price, protection rule ±5 %, supplier selection |
| `ppc-katalog` | `crates/ppc-katalog` | Products, manufacturers, groups, media (10 images + 3D), price lists (`ppc-feed`), price runs, approval, time limits, attributes and compatibility with the database |
| `ppc-kompat` | `crates/ppc-kompat` | Attribute templates and rule engine of the compatibility check (KOM-01, KOM-02) |
| `ppc-aufgabe` | `crates/ppc-aufgabe` | Page "Offene Punkte" (open items): catalogue of types, one item per type and reference; client and receiver for the IT ticket system ([contract](docs/schnittstellen/ticketsystem.md)) |
| `ppc-lager` | `crates/ppc-lager` | Warehouses, storage locations, stock, reservations, transfers, stock rule, availability K-07, reorder proposal |
| `ppc-kunde` | `crates/ppc-kunde` | Customers: account, company users with approval right and budget, addresses, conditions, lock, deletion request |
| `ppc-auftrag` | `crates/ppc-auftrag` | Orders on invoice: checkout state, order limit, approvals, acceptance, deadlines ([docs/kunden-auftraege.md](docs/kunden-auftraege.md)) |
| `ppc-docgen` | `crates/ppc-docgen` | Documents as PDF/A-3b with Typst, embedded e-invoice ebInterface 6.1 and Factur-X, Peppol UBL, EPC QR, storage with hash in the journal and WORM ([docs/belege.md](docs/belege.md)) |
| `ppc-admin` | `crates/ppc-admin` | Admin API: passkey sign-in (WebAuthn), four admin levels, sessions, level 4 operations, office network only |
| `ppc-sprache` | `crates/ppc-sprache` | English version of the messages on output ([docs/sprachen.md](docs/sprachen.md)) |

| Folder | Contents |
|---|---|
| `migrationen/` | SQL migrations `NNNN_name.sql` with reverse script `NNNN_name.zurueck.sql` (0001 journal, 0002 seals and number series, 0003 exports and admin actions, 0004 6-digit document number and payment reference, 0005 timestamps, 0006 CRADiPa evidence, 0007 catalogue, purchasing, prices, 0008 warehouses, attributes, open items, 0009 documents, 0010 admin access, 0011 to 0022 ShopLab, 0023 customers and orders, 0024 IT tickets, 0025 evidence and highest limits) |
| `journal/vektoren-v1.json` | 20 fixed test vectors of the hash contract (ch. 40); every implementation must pass them |
| `ci/` | all checks as scripts, independent of GitHub (ADR-26) |
| `betrieb/` | daily seal run (`siegel-taeglich.sh`) with systemd service and timer, ticket run and receiver for ticket notifications |
| `oeffentlich/` | transparency and CRA page, basic framework (`security.txt`); shop FAQ (`faq/`) |
| `sicherheit/` | Assessments of security advisories, audits ([procedure](docs/sicherheitsaudit.md), [SECURITY.md](SECURITY.md)) |
| `sprachen/` | Texts of all user interfaces per language and English messages ([docs/sprachen.md](docs/sprachen.md)) |
| `vorlagen/` | Typst template of the documents (`belege/beleg.typ`) and font Source Sans 3 (`schriften/`) |
| `docs/schnittstellen/` | Contracts SD-01 to SD-03 for signing service, timestamp and WORM |

## Building and checking

Rust from 1.88 (edition 2024; `ppc-docgen` and therefore `ppc-core` from 1.92 because of Typst), no `unsafe`, no floating point numbers for amounts (Clippy forbids `float_arithmetic`).

```sh
ci/pruefen.sh          # format, Clippy, tests, test vectors with ppc-verify, languages, secret scan
ci/db-test.sh          # database and TLS tests against a disposable PostgreSQL (from 16) or PPC_TEST_DATABASE_URL, plus smoke test
ci/sicherheitsbericht.sh # security report according to the CRA (traffic light, Markdown + JSON), online on the branch sicherheitsberichte
ci/sim-test.sh         # seal run against the ShopTest simulators (SHOPTEST=../shoptest), with faults
ci/ticket-test.sh      # ticket client and receiver against ticket-sim from ShopTest, with faults
ci/belege-pruefen.sh   # documents: veraPDF PDF/A-3b, XML schema, Schematron EN 16931 and Peppol (Java, Maven)
ci/cradipa-test.sh     # contract SD-04 to SD-07 against the real CRADiPa (CRADIPA=../cradipa, fixed commit)
ci/tls-zertifikate.sh  # test CA and server certificate for the TLS tests
ci/lieferkette.sh      # cargo-deny, embedded SBOM (cargo auditable), CycloneDX
ci/reproduzierbar.sh   # two builds in separate directories, the checksums must be equal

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

GitHub Actions (`.github/workflows/ci.yml`) only calls these scripts.

## Licence

| Part | Licence |
|---|---|
| Program code (Rust, C#, Swift, Kotlin, JavaScript, scripts) | [Apache-2.0](../LICENSES/Apache-2.0.txt) (also `LICENSE`) |
| Font Source Sans 3 (`vorlagen/schriften/`) | [SIL OFL 1.1](vorlagen/schriften/LICENSE-SourceSans3.md) |
| Documentation, CRA and transparency page (`oeffentlich/`), legal notices | [CC0 1.0](../LICENSES/CC0-1.0.txt), public domain |

Decision by Wolfgang Preier on 6.12.2026 (ShopPlan, open item O-44).

The names "PPC" and "Penguin Power Communication" and the penguin logo are not covered by either licence (Apache-2.0 section 6).

Co-authors: OpenAI Codex, Google Antigravity (Gemini)

Maintain German and English documents together. Check the language pairs with `node ci/languages.mjs`. Optionally give a Git reference as the basis for comparison.
