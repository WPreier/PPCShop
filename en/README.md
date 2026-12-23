> English machine translation for review · Co-author OpenAI Codex · [German source](../README.md)

# PPCShop

[AP-11 · Background jobs](docs/ap11.md)

[AP-12 · M-Con discard test](docs/ap12.md)

[Deutsch](../README.md) · [server console](docs/console.md) · [Languages](docs/sprachen.md)

[AP-10 and CSV templates](docs/ap10.md) · Co-author: OpenAI Codex

PPC webshop created according to ShopPlan.

Planning and specification: Repository [ShopPlan](https://github.com/wpreier/shopplan) (as per this code: Plan 1.0.45, [Acceptance checks](docs/abnahme.md)).
Simulators for bank and parcel service: Repository [ShopTest](https://github.com/wpreier/shoptest).

## Status

**Version 0.8.29. Module week 3 includes the core of the document ([Receipt](docs/belege.md)). Stage 0 ‘Fundament and internal order processing': Module Week 1 (excluding Staging and Let's Encrypt) and Module Week 2 (Seal, Number circles with payment reference, Exports, Admin actions, daily run, page `/siegel/`, Time stamp, WORM and signage service; real suppliers still open, tested against the ShopTest simulators). The connection of CRADiPa (`ppc-cradipa`, contract SD-04 to SD-09, tested against the real CRADiPa) and module week 4 catalog and prices (article with up to 10 images and a 3D view, price lists of distributors, calculation, protection rules, release) with compatibility check, lagering, availability K-07 and the page "Open Points" . From Module Week 5 of the core of the Admin API (`ppc-admin`: Passkeys, four admin levels, meetings, office network only).**
What exactly is implemented and what is missing: [docs/level-0.md](docs/stufe-0.md). Findings concerning `sedat-kern`: [docs/sedat-kern.md](docs/sedat-kern.md). Daily seal run: [docs/operational seal.md](docs/betrieb-siegel.md). Catalogue and prices: [docs/catalogue-price.md](docs/katalog-preis.md). Lager, compatibility, open points: [docs/lager-kompat.md](docs/lager-kompat.md). Admin API: [docs/admin-api.md](docs/admin-api.md).

| Crate | Path | Purpose |
|---|---|---|
| `ppc-uhr` | `crates/ppc-uhr` | System clock and test clock running forward only (ADR-16) |
| `ppc-journal` | `crates/ppc-journal` | Hash contract v1, canonical JSON (RFC 8785), chain test, Merkle tree (RFC 9162) |
| `ppc-verify` | `crates/ppc-verify` | independent test programme for journal and seal, **written separately**, without dependence on `ppc-journal`, signature check with RustCrypto |
| `ppc-db` | `crates/ppc-db` | Migration run with protocol, checksum and reverse script; Book via `journal.buchen()`; Journal export; Exports and admin actions (stages, IT ticket); TLS 1.3 with X25519MLKEM768 as database, counted relapse |
| `ppc-core` | `crates/ppc-core` | Core service; currently `migrieren`, `zuruecknehmen`, `journal-export`, `preise-berechnen`, `preisfristen`, `beleg-erzeugen`, `belege-archivieren` |
| `ppc-siegel` | `crates/ppc-siegel` | Seal format v1, key pairs per purpose, signature Ed25519 + ML-DSA-65 (AWS-LC) |
| `ppc-signer` | `crates/ppc-signer` | Signing service: signed only complete following seal, protocol; CLI for keys and seals |
| `ppc-ledger` | `crates/ppc-ledger` | The journal (Merkle root of the documents) is sealed, writes `siegel-NNNNNN.json` and the page `/siegel/`, picks up timestamps, leaves in the WORK, book SIEGEL_RELECT |
| `ppc-beleg` | `crates/ppc-beleg` | Document numbers and numerical payment reference (MOD 97-10) |
| `ppc-netz` | `crates/ppc-netz` | common HTTP client (rustls with AWS-LC) |
| `ppc-zeitstempel` | `crates/ppc-zeitstempel` | Get and check RFC-3161 timestamp |
| `ppc-worm` | `crates/ppc-worm` | WORLD storage via S3 Object Lock (SigV4) |
| `ppc-cradipa` | `crates/ppc-cradipa` | Connection of CRADiPa (CCE v0.1, HMAC v1, relapse, catalog API), contract `docs/schnittstellen/cradipa.md` |
| `ppc-preis` | `crates/ppc-preis` | Full-paying price calculation, rounding, discount order, season, 30-day low price, protection rule ±5 %, supplier choice |
| `ppc-katalog` | `crates/ppc-katalog` | Articles, manufacturers, groups, media (10 pictures + 3D), price lists (`ppc-feed`), price runs, release, deadlines, characteristics and compatibility with the database |
| `ppc-kompat` | `crates/ppc-kompat` | Features templates and the compatibility check rule engine (COM-01, COM-02) |
| `ppc-aufgabe` | `crates/ppc-aufgabe` | Page "Open points": type catalog, one point per type and reference, IT ticket ID |
| `ppc-lager` | `crates/ppc-lager` | Stock, Store locations, Reserves, Change, Storage policy, Availability K-07, Reorder proposal |
| `ppc-docgen` | `crates/ppc-docgen` | Documents embedded as PDF/A-3b with Typest, E-bill ebInterface 6.1 and Factur-X, Peppol-UBL, EPC-QR, storage with Hash in the Journal and WORM ([docs/belege.md](docs/belege.md)) |
| `ppc-admin` | `crates/ppc-admin` | Admin API: Passkey login (WebAuthn), four admin levels, meetings, Level 4, Office network only |
| `ppc-sprache` | `crates/ppc-sprache` | English version of the messages on output ([docs/sprachen.md](docs/sprachen.md)) |

| Folder | Contents |
|---|---|
| `migrationen/` | SQL migrations `NNNN_name.sql` with reverse script `NNNN_name.zurueck.sql` (0001 Journal, 0002 Seals and Number Circles, 0003 Exports and Admin Actions, 0004 Document Number 6-digit and Payment Reference, 0005 Time Stamps, 0006 CRADiPa Evidence, 0007 Catalogue, Purchase, Price, 0008 Books, Characteristics, Open Points, 0009 Documents, 0010 Admin Access) |
| `journal/vektoren-v1.json` | 20 permanent test vectors of the Hash Treaty (Ch. 40); all implementations must be completed |
| `ci/` | all tests as scripts, independent of GitHub (ADR-26) |
| `betrieb/` | daily seal run (`siegel-taeglich.sh`) with systemd service and timer |
| `oeffentlich/` | Transparency and CRA side, basic framework (`security.txt`), shop FAQ (`faq/`) |
| `sicherheit/` | Assessments of security reports, audits ([procedures])](docs/sicherheitsaudit.md), [SECURITY.md](SECURITY.md)) |
| `sprachen/` | Texts of all user interfaces per language and English messages ([docs/sprachen.md](docs/sprachen.md)) |
| `vorlagen/` | Typest template of supporting documents (`belege/beleg.typ`) and font source Sans 3 (`schriften/`) |
| `docs/schnittstellen/` | Contracts SD-01 to SD-03 to sign service, timestamp and WORK |

## Build and test

Rust from 1.88 (Edition 2024; `ppc-docgen` and with it `ppc-core` because of Typest from 1.92), no `unsafe`, no floating point numbers for amounts (Clippy forbids `float_arithmetic`).

```sh
ci/pruefen.sh          # Format, Clippy, Tests, Testvektoren mit ppc-verify, Geheimnissuche
ci/db-test.sh          # Datenbank- und TLS-Tests gegen eine Wegwerf-PostgreSQL (ab 16) oder PPC_TEST_DATABASE_URL, dazu Rauchtest
ci/sicherheitsbericht.sh # Sicherheitsbericht nach CRA (Ampel, Markdown + JSON), online auf dem Zweig sicherheitsberichte
ci/sim-test.sh         # Siegellauf gegen die ShopTest-Simulatoren (SHOPTEST=../shoptest), mit Störungen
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
  PPC_DATABASE_URL=… cargo run -p ppc-ledger -- siegeln siegel/
cargo run -p ppc-verify -- siegel siegel/ journal.jsonl schluessel/journal-2027-1.oeffentlich.json
cargo run -p ppc-ledger -- siegel-seite siegel/ index.html
PPC_DATABASE_URL=… cargo run -p ppc-ledger -- veroeffentlicht siegel/siegel-000001.json siegel_repo ppcshop-siegel@<commit>
PPC_DATABASE_URL=… cargo run -p ppc-katalog --bin ppc-feed -- einlesen <lieferant> preisliste.csv
PPC_DATABASE_URL=… cargo run -p ppc-core -- preise-berechnen <lieferant>
```

GitHub Actions (`.github/workflows/ci.yml`) only calls these scripts.

## Licence

| Part | Licence |
|---|---|
| Program code (Rust, C#, Swift, Kotlin, JavaScript, scripts) | [Apache 2.0](../LICENSES/Apache-2.0.txt) (including `LICENSE`) |
| Font Source Sans 3 (`vorlagen/schriften/`) | [SIL OFL 1.1](vorlagen/schriften/LICENSE-SourceSans3.md) |
| Documentation, CRA and transparency page (`oeffentlich/`), Legal Notices | [CC0 1.0](../LICENSES/CC0-1.0.txt), public-private |

Decision by Wolfgang Preier on 6.12.2026 (ShopPlan, open point O-44).

The name "PPC" is not covered by either license (Apache-2.0 section 6).

Co-authors: OpenAI Codex, Google Antigravity (Gemini)

Update German and English documents together. Run `node ci/languages.mjs` to check coverage. Supply a Git reference to compare changes.
