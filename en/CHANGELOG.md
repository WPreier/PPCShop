> English machine translation for review · Co-author OpenAI Codex · [German source](../CHANGELOG.md)

# Amendments

## 0.8.31 – 2026-12-23

Claude on behalf of Wolfgang Preier. All user interfaces are now available in 31 European languages ([Languages](docs/sprachen.md)).

* New: Maltese, Luxembourgish, Norwegian, Icelandic, Albanian, Bosnian and Serbian in Latin script.
* Administration: complete in all 31 languages, previously only German and English. A selection list replaces the links, and the open view is kept when the language changes.
* Seal page: now also in Irish and Turkish.
* The shop recognises browsers set to Norwegian (`no`, `nn`) and Montenegrin (`cnr`).
* Programs, database, journal and seals are unchanged. Error messages from the server stay German and English.
* The translations were made by an AI and have not yet been reviewed by native speakers.

## 0.8.30 – 2026-12-23

Claude on behalf of Wolfgang Preier. The folder and files of the seals now have the same names as in the repository `ppcshop-seal`.

* Folder `siegel/` → `seal/`, files `siegel-NNNNNN.json` and `.tsr` → `seal-NNNNNN.json` and `.tsr`, repository `ppcshop-siegel` → `ppcshop-seal`, page `/siegel/` → `/seal/`. This also applies to the object names in WORM storage ([SD-03](docs/schnittstellen/worm.md)).
* `ppc-ledger` and `ppc-verify` only read the new file names. No seals have been published yet, so nothing needs to be renamed.
* The clone on the server is at `/var/lib/ppcshop/seal`. If you already created it at `/var/lib/ppcshop/siegel`, move the folder, change `PPC_SIEGEL_REPO` in `/etc/ppcshop/siegel.env` and reinstall `ppc-siegel.service` ([Operation](docs/betrieb-siegel.md)).
* Unchanged: commands, script and service names, environment variables, event types, journal, hash contract and seal format.

## 0.8.29 – 2026-12-23

Claude on behalf of Wolfgang Preier. The application is now also available in English and prepared for 22 EU languages ([Languages](docs/sprachen.md)).

* The texts of all user interfaces are in the new folder `sprachen/`. `ci/sprachen.mjs` generates the files for shop, administration and seal page from it and checks that they are complete.
* Shop: 24 languages, chosen through `?lang=` or the browser language, without storage in the browser. Missing translations (loading error, keyboard layout) added.
* Seal page in 22 languages, one file per language.
* Administration: further languages are possible through a template, currently German and English.
* New crate `ppc-sprache`: program messages in English with `PPC_LANG=en`. The admin API additionally returns `error` and `hint`.
* Documents in English with `"sprache": "en"`, template 3.
* Journal, hash contract and seals are unchanged.
* Fixed: the smoke test in `ci/db-test.sh` still called `ppc-admin einrichten`, which has not existed since 0.8.13, and could abort at random. GitHub does not run this part, so it had gone unnoticed.
* The translations were made by an AI and have not yet been reviewed by native speakers.

## 0.8.28 – 2026-12-21

Co-author OpenAI Codex. ShopLab 0.8.28 connects personal pricing, address selection, credit and external test stock to invoice test orders. A confirmation and the latest 50 orders are available per contact. Austrian addresses only, no invoicing, mail, payment or dispatch.

## 0.8.27 – 2026-12-21

Co-author OpenAI Codex. ShopLab requires SeDat 0.3.3 for outbound PROXY overrides. Accept streamed JSON through the proxy and enforce a 32 KiB limit even without Content-Length.

## 0.8.26 – 2026-12-21

Co-author OpenAI Codex. ShopLab 0.8.26 supports personal invitations after invoice approval. The administrator confirms the contact and revision with a passkey. The contact registers a discoverable passkey at the shop. Editing or locking the customer invalidates sessions and outstanding invitations. Customer pricing, credit checks and invoice ordering still need to be connected.

## 0.8.25 – 2026-12-21

Co-author OpenAI Codex. Wolfgang Preier decided on 21 December 2026 to launch PPCShop without legacy data. O-40 does not apply to this shop and is not a launch dependency. Future shops may opt into migration. ShopLab 0.8.25 creates direct customers manually with new numbers, contacts, addresses and terms. Test approval for invoice purchases requires a passkey. Account access, order checks and actual invoicing remain separate.

## 0.8.24 – 2026-12-21

Co-author OpenAI Codex. ShopLab 0.8.24 tests AP-14 with synthetic customers, addresses, open items and contract snapshots. Preview shows mappings and balances. Level 3 approves the reviewed package with a passkey. Replaying a package does not duplicate records. O-40, real data, individual pricing, invitations and invoice purchases remain open.

## 0.8.23 – 2026-12-21

Co-author OpenAI Codex. ShopLab 0.8.23 uniquely identifies SKUs by manufacturer, supplier, manufacturer part number and optional batch. Groups inherit public attributes via the primary path and support rule-based memberships. Administrators may opt into a private-PC cookie with two hours of idle time and a twelve-hour hard limit.

## 0.8.22 – 2026-12-21

Co-author OpenAI Codex. PPCShop 0.8.22 introduces a central register of supplier, manufacturer, group, product and customer reference numbers. One primary group determines pricing. Additional memberships and multiple parents enable alternate navigation without duplicating products. AP-14 will add customer records.

## 0.8.21 – 2026-12-21

Co-author OpenAI Codex. Products loads the list immediately and identifies an empty catalog. In the product editor the name generates an editable ID. Asus becomes `asus`, Mini-PC becomes `mini-pc` and haym.infotec becomes `haym-infotec`. Display names stay unchanged. Enter a two-letter manufacturer country code. The reason is prefilled. Check the confirmation and counts after saving. Duplicate IDs produce an inline message. Missing master data types are offered first. A master record alone does not create a product.

## 0.8.20 – 2026-12-21

Co-author OpenAI Codex. ShopLab 0.8.20 adds product editing, master data, CSV mapping, price calculation, history and passkey approval. Only released listings reach the demo store. AP-14 follows with existing customers and invoice payments. O-24 remains open.

## 0.8.19 – 2026-12-21

Co-author OpenAI Codex. ShopLab template editor, passkey approval, revision history, restore, paper workflow and queue monitoring.

## 0.8.18 – 2026-12-21

Co-author OpenAI Codex. Browser session restoration, template 2, domestic payment rules and corrected shop domain.

## 0.8.17 – 2026-12-21

Co-author OpenAI Codex. AP-12 · Verified PDF preview, download and bilingual sample withdrawal acknowledgement.

## 0.8.16 – 2026-12-21

Co-author OpenAI Codex. AP-12 · Isolated Mailpit test with three PDF samples and raw message verification.

## 0.8.15 – 2026-12-21

Co-author OpenAI Codex. AP-12 · M-Con discard test · M-Con HMAC v2 · HTTP 202/200 · SHA-256.

## 0.8.14 – 2026-12-21

Co-author OpenAI Codex. AP-11 transactional outbox, lease recovery, local receiver, admin filters and audited releases.

## 0.8.13 – 2026-12-20

Co-author OpenAI Codex. Interactive administration over SSH or local terminals, PPC customer 02 and SMTP heartbeat.

## 0.8.12 (20.12.2026) · Local console checks

Co-author OpenAI Codex. Recheck the terminal before modifying accounts. Add lockout regression tests, an English operator guide and documentation parity checks.

## 0.8.11 (20.12.2026) · Local console

Co-author OpenAI Codex. Migration 0011, Account Management, Locking and Notifications. Admin DE/EN, shop with 24 languages, light and dark. English documentation as a machine translation for review.

## 0.8.10 (20.12.2026) · Accounts and passkeys

Co-author: OpenAI Codex. Internal accounts, requests, confirmation link, cancellation and execution. Level 4 remains mandatory.

## 0.8.9 (20.12.2026) · Internal administration

Co-author: OpenAI Codex. Passkey registration and registration, item list and individual CSV drafts with preview. The admin interface remains separate from the public shop.

## 0.8.8 (20.12.2026) · Shoplab

Co-author: OpenAI Codex. Static test catalog, shopping cart, invoice preview, mobile and desktop browser sample, TLS operation and M-Con test with signature version 2. No real order. See [holding](docs/shoplab.md).

## 0.8.7 (17.12.2026) · PPC Seals

Co-author: OpenAI Codex. Internal interface SD-10 and isolated contract test. No real shipment. Mumo is possible if available and allowed for EU use.

## 0.8.6 (17.12.2026) · AP-10 and CSV patterns

Co-author: OpenAI Codex. Asynchronous transfer to fixed core pool, deadlines for PostgreSQL and HTTP, overload and restart tests. CSV templates for field assignment. No product proof. Details in docs/ap10.md.

## 0.8.5 (16.12.2026) · Consistency check with ShopPlan 1.0.37

Co-author: OpenAI Codex. Documentation level c37ebfa to 1.0.35. Contract IF-11, release status, test reference and phase acceptance updated. No change in Rust logic.

## 0.8.4 (16.12.2026): Documentary document according to ShopPlan 1.0.34

Who: Claude on behalf of Wolfgang Preier (Decision O-108 per card, 16.12.2026, 17:40: also company credit cards via Stripe). What: `docs/abnahme.md`, README, `docs/stufe-0.md` and version number; no program code. Phase 2 `pay-stripe` for `pay-mpay24`.

## 0.8.3 (16.12.2026): Documentary document according to ShopPlan 1.0.33

Who: Claude on behalf of Wolfgang Preier (reply of 16.12.2026 to the review of the Codex revision: "all in main mergen). What: only documentary and version number, no program code.

* `docs/abnahme.md` switched: no test protocols by hand, each scenario ID gets an automatic test, coverage report on `ShopPlan/tests/abdeckung.mjs`"Report to Wolfgang only if there is a deviation. Payments after sales phase (ShopPlan 53, as at 1.0.33). SD-06: Reporting route until 11.12.2027.
* README and `docs/stufe-0.md`The version is version 0.8.3 and the reference ShopPlan 1.0.33 (previously 0.8.1 and 0.8.1 respectively after the merging of PR 17 and 18). Plan 1.0.20).
* The entry "Documentation for 0.8.1

## 0.8.2 (16.12.2026): CI-Job receipts robust

Who: Claude (Bugfixing after red CI job on main d85b878; rule by Wolfgang Preier: Report and fix errors in all repos). What: `ci/belege-pruefen.sh`, no program code.

* Maven calls `maven-dependency-plugin` now fully indicated in the proven version 3.8.1 to instead of using the abbreviation `dependency:`. Cause of the error: The abbreviation dissolves Maven to the latest version 3.11.0, whose JAR `repo.maven.apache.org` The GitHub runners did not deliver (404), although the metadata already mentions them. In the CI, this failed three times ("No plugin found for prefix 'dependency'), a first attempt with fixed 3.11.0 as well. Actually, according to the third CI run: `repo.maven.apache.org` throttling the GitHub runners (HTTP 429). Therefore, the script now loads via the public Google mirror of Maven Central (`ci/belege/settings.xml`) with a strict checksum check (`-C`). The results of the study are as follows: `-U`.
* The cache of the test tools is now valid after checksum of the `pom.xml` instead of after file time. The `pom.xml` after each fresh checkout newer than the cache, the cache in the CI thus ineffective.
## Documentation on 0.8.1 (16.12.2026)

Co-author: OpenAI Codex. Status overview updated and acceptance orders linked to ShopPlan 1.0.31. No new binary status.

## 0.8.1 (16.12.2026): Interpretation confirmed

Who: Claude on behalf of Wolfgang Preier (confirmation 16.12.2026, 00:52: all ten interpretations of the documents and A-ADM-01 to A-ADM-07 "ok, "Plan please follow, document everything). What: just documentary, no code changed.

* `docs/belege.md`: Interpretations 1 to 10 are marked as confirmed (design with word mark, color and font; own event types; payment reference on each document; UID limit; reminder levels; Peppol; BEL-03 to BEL-05; Rust 1.92; sample data; quick xml evaluation).
* `docs/admin-api.md`: Interpretations A-ADM-01 to A-ADM-07 as confirmed.
* `docs/belege.md`, Tests: assignment of scenarios corrected. ShopPlan already sets BEL-03 to BEL-05 as mail scenarios; they remain open until mail delivery, BEL-07/08 (Peppol via ecosio) are built only as a preliminary stage (UBL generated and tested). Auslegung 7 entsprechend berichtigt.
* `docs/stufe-0.md`: Module week 3 (stocks) as built entered in 0.8.0, confirmations noted.

## 0.8.0 (15.12.2026): AP-2 supporting documents

Who: Claude on behalf of Wolfgang Preier (release of the work packages AP-0 to AP-9, 11.12.2026 23:07; merge released 15.12.2026 23:33). What: Work package AP-2, module week 3 documents (ShopPlan chap. 08, 12, 17, 40; BEL-01 to BEL-07).

* New Crate `ppc-docgen`: Model of evidence `beleg/1` (Cent, Thousandths, no floating point numbers), invoice with tax per category and set, mandatory information according to § 11 VATG, e-bill ebInterface 6.1 and Factur-X (CII D16B, EN 16931) embedded in PDF/A-3b, Peppol BIS Billing 3.0 (UBL 2.1) separated, EPC QR code with the payment reference, typest template for invoice, credit note, delivery note, order confirmation, reminder and offer; same data results in the same PDF byte for byte; file with number from `ppc-beleg`, Hash in the Journal and WORLD Archive.
* Migration 0009: Tables `beleg.beleg`, `beleg.datei`, `beleg.archiv`, unchangeable (no UPDATE, DELETE, TRUNCATE), hash verification, payment reference and sums in the database; event types DELIVERY RECOMMENDS and RECOGNITIONS.
* `ppc-core beleg-erzeugen` and `belege-archivieren`.
* `ci/belege-pruefen.sh` and CI job `belege`: veraPDF (PDF/A-3b), XML Schema ebInterface/CII/UBL, Schematron EN 16931 and Peppol with countertest; smoke test against the WORM simulator extended.
* Tests: 11 without and 5 with database (including 50 parallel invoices without any gaps).
* Documentary `docs/belege.md` The first is the "C.A. Design without logo, color, font).
* New dependencies: Typest 0.15.1 (Apache-2.0, needs Rust 1.92 for this Crate), qrcodegen 1.8 (MIT), font source Sans 3 (OFL 1.1); only for tests lopdf 0.48 and roxmltree. Two notifications of quick-xml evaluated by Typest: not affected.
## 0.7.0 (15.12.2026): AP-3 Admin API core

Who: Claude on behalf of Wolfgang Preier (release of the work packages AP-0 to AP-9 on 11.12.2026, 23:07; WebAuthn basis "Own examination on aws-lc-rs" on 11.12.2026, 23:21. When: 11/12.12.2026, Merge released by Wolfgang on 15.12.2026, 22:33. What: Module Week 5, Part a (ShopPlan chap. 13, 14, 41 §4 / O-82, 48 §2.3, O-30).

* New Crate and Programme `ppc-admin`: registration with passkey (WebAuthn Level 3, ES256/EDDSA/RS256, UV mandatory, counter check), own narrow test on AWS-LC with strict CBOR reader; sessions (empty 30 min, maximum 12 h, tokens stored only as SHA-256); four admin levels with highest level per account; level 3 with single confirmation (bound to path and body) or release session 15 min; level 4 as a process with display on second device, hardware key and 24 h waiting time; office network only; machine access with protocol v1 (`PPC-ADMIN-v1`) only reading; lock after 5 attempts to fail; every writing action as ADMIN_ACTION with reason and IT ticket ID.
* First access `ppc-admin einrichten <konto> <name>` via the server console, only as long as no valid passkey exists.
* Migration 0010 (reserved for AP-3): Scheme `admin` (accounts, passkeys, setup codes, meetings, challenges, transactions, messages, log-in), event type `ADMIN_PASSKEY_REGISTRIERT`, confirmation `server_konsole` in `journal.admin_aktion` for: `admin.einrichten`; no DELETE; dismantling only without accounts. 0009 remains free for AP-2.
* `ppc-db`: `Bestaetigung::ServerKonsole`.
* Tests: 11 unit tests (CBOR according to RFC 8949, base64url, WebAuthn, networks, stages, random input), database test ADM-01 with software authenticator, rights of `ppc_verify`; smoke test `ppc-admin einrichten`; existing decommissioning tests are supplemented by 0010.
* Documentary `docs/admin-api.md` with OpenAPI and seven versions A-ADM-01 to A-ADM-07 for confirmation (including no MDS3 test of the attestation, TLS still open before the service).
* No new external dependencies (`cargo deny` green).

## 0.6.0 (11.12.2026)

Who: Claude on behalf of Wolfgang Preier ("Go ahead in the plan, 10.12.2026 23:38). What: Module Week 4 second part: Compatibility check, tabs, open points (ShopPlan chap. 05, 07, 38, 47 G-04, 48 §2 and §3).

* New Crate `ppc-kompat` (without database): feature templates for 14 categories (SV-11) and rule engine with "passt" "passt" or "unknown" including reasons: socket, memory type, design, clock, slots, maximum memory, form factor, graphics card length, power supply (75 W base load, 20 % reserve), drive shafts, connectors (Thunderbolt COM-01 and COM-02.
* New Crate `ppc-aufgabe`: page "Open Points" (Ch. 48 §2) with the catalogue of types as enumeration, numbers `OP-<Jahr>-<laufend>`, maximum one open point per type and reference, reset, completion with duration and IT ticket ID, queue to ticket system.
* New Crate `ppc-lager`: Warehouse rules per item and warehouse (minimum or "externally sufficient"), availability K-07, storage locations, inventory, receipt of goods (also for an order), inventory correction and storage rules as admin action level 2, relocation with transit (LAG-01), reservations with expiration and fixed assignments (G-04), time-limit run, open point "minimum warehouses went under" with reorder proposal, confirmation places a supplier order (no automatic reorder, O-101).
* `ppc-katalog`: Type of article (goods, services, subscription, package), category and characteristics (`kompat`), goods can only be published with stock rules for each store (Chapter 48 §3.1), open point "Price release" at any price proposal (A-26) including IT ticket ID at release.
* Migration 0008: Schemes `lager` and `aufgabe`Table `einkauf.bestellung`Columns `art`, `kategorie`, `merkmale` (GIN index) in `katalog.artikel`, Camp `pilgersdorf`; 4 new event types; no DELETE; dismantling only without storage, feature and task data.
* `ppc-core reservierungen-ablaufen`, `offene-punkte`, `aufgabentypen`; `preise-berechnen` then refreshes the reordering proposals.
* Tests: 14 new unit tests, 4 new database tests (K-07, RF-29, G-04, LAG-01, COM-01/02, minimum stock, reorder, rights), price release test checks the open points; smoke test extended.
* Documentary `docs/lager-kompat.md` with designs (power supply reserve, supply range, minimum storage point only if not already ordered).
* No new external dependencies; safety report GREEN.

## 0.5.1 (10.12.2026)

Who: Claude on behalf of Wolfgang Preier (decision 10.12.2026, 22:21: "The rounding is ok. Price jump max. 20% otherwise a manual release must be made. What: Protection rule.

* `ppc_preis::schutz::Schwellen::default().sprung` from 30% to 20%: a price that deviates from the current price (up or down) is never published automatically, but is always presented as a proposal with the reason "price jump" for release.
* New test `sprungschwelle_20_prozent` (exactly 20% no jump, +25% and −21% jump).
* Documentary `docs/katalog-preis.md`: jump threshold 20 %; rounding `…,90` for accessories confirmed (own product group with `komma90`).

## 0.5.0 (10.12.2026)

Who: Claude on behalf of Wolfgang Preier ("Yes please start anew, 10.12.2026 21:54, with catalogue and prices). What: Module week 4 Catalogue and prices (ShopPlan, chap. 07, 35 SV-09, 47 A-25/A-26, 48 §4), quantity frame 1000 articles with up to 10 images each and a 3D view, up to 10 price updates per day.

* New Crate `ppc-preis` (without database, integer): Calculation of effective EC → Production price → List price with surcharge, product and group discount, minimum surcharge and rounding (`…9,90`, `…,90` or cents per group); final price at the cash desk in fixed order (squares from 11 pieces, highest customer discount, promotion, minimum surcharge, payment method; no payment method surcharge); 30-day low price (§ 9a PrAG); protection rule ±5 % against the reference price with jump threshold 30%; O-94 after 24 hours; supplier choice by category, date and price (O-99).
* New Crate `ppc-katalog`: Article, manufacturer (GPSR Art. 19, actor for CRADiPa via `ppc-cradipa`), groups; media with format recognition from bytes (AVIF, WebP, JPEG, PNG, GLB 2.0), content-addressed; price lists as CSV with format per supplier and plausibility check (whole run discarded in case of errors or significantly smaller file); price runs with publication or suggestion; release and discard only with admin level 3 and IT ticket; program `ppc-feed`.
* Migration 0007: Schemes `katalog`, `einkauf`, `preis`; new role `ppc_feed` (staging only); 8 new event types (`nur_information`; limits for images, 3D view and season in the database; `NOTIFY ppc_preis` any price change; dismantling only without catalogue and price events.
* `ppc-core preise-berechnen <lieferant>` and `ppc-core preisfristen`.
* Tests: 29 new unit tests, 7 database tests (IMP-01 to IMP-03, PRE-01, A-25, A-26, O-94, rolls, media, 1000 × 10 batch scaffolding with chain testing), smoke test around `ppc-feed` The
* Documentary `docs/katalog-preis.md` with interpretations (IMP-02, PRE-01, jump threshold) and what is still open in week 4.
* New dependency `csv` 1.4 (BurntSushi, MIT/Unlicense); safety report GREEN.

## 0.4.1 (10.12.2026)

Who: Claude on behalf of Wolfgang Preier ("Please continue, 10.12.2026 02:30). What: SD-08 way 1, every CRADiPa-proof comes into the journal and thus into the daily seal (ShopPlan chapter 50 §7 step 4).

* Migration 0006: Event types `COMPLIANCE_GEPRUEFT`, `VERPACKUNG_BEWERTET`, `EPR_GEBUCHT`, `EPR_MONATSBELEG`, `MELDUNG_ENTWURF`, `MELDUNG_ABGESCHICKT`, `NACHWEIS_ERFASST`, all `nur_information`; Decommissioning only without such events.
* `ppc_cradipa::journal`: Booking requests with canonical payload without floating point, proof hashes in `doc_sha256`, `event_id` as UUID v5 (same proof = no second event).
* Database test book a real `COMPLIANCE_GEPRUEFT` as `ppc_core` and checks repetition and decommissioning lock.
* Contract `docs/schnittstellen/cradipa.md` Version 2 (§7 Table of events).

## 0.4.0 (10.12.2026)

Who: Claude on behalf of Wolfgang Preier (Commissioned 10.12.2026, 01:34: Install CRADiPa via interface, no double development; decisions O-104 to O-106, release 02:00). What: Connection of CRADiPa (ShopPlan Kap. 50).

* New Crate `ppc-cradipa`: Data envelope CCE v0.1 (loss-free against the 5 reference vectors of CRADiPa), illustration shop article → CCE, CCE-Hash v1 for journal and seal, client for `cradipa-edge` with HMAC v1 (SD-04 product data and traffic light, SD-05 PPWR and EPR, SD-06 monitoring and ENISA draft, SD-07 pass), repeat with waiting time, relapse to the last saved pass, catalog API `GET /api/v1/compliance/katalog` with registration examination; and `etag`.
* Contract `docs/schnittstellen/cradipa.md` (Version 1, valid after O-105) with test vector of the registration.
* `ppc-signer::protokoll::signierzeile_fuer`: Signing line with its own log identifier per service (`PPC-CRADIPA-v1`), SD-01 unchanged.
* `ci/cradipa-test.sh` and CI job `cradipa`The real CRADiPa is based on a fixed commit (245668c) and plays through the contract.
* New findings of CRADiPa: CR-08 (EPR-booking without idemopotence, double mass at repetition; the shop therefore never repeats them), CR-09 (PPWR-response without volume).

## 0.3.2 (10.12.2026)

Who: Claude on behalf of Wolfgang Preier (decision 10.12.2026, 01:26: instead of NLnet only FLOSS/fund). What: Funding data.

* `.well-known/funding-manifest-urls`: refers to the joint promotion Manifesto `funding.json` The repository ppc-sealservice, where this repository is registered as a project "PPCShop PQ-Journal"

## 0.3.1 (9.12.2026)

Who: Claude on behalf of Wolfgang Preier (9.12.2026, 23:42: Security audit and regular security report according to CRA, stored online).

* `ci/sicherheitsbericht.sh`: Markdown + JSON safety report with traffic lights from cargo deny, component number, search for secrets and own reviews (`sicherheit/bewertungen.toml`==References==
* Workflow `Sicherheitsbericht`: weekly, after each merge and by hand; puts each report on the branch `sicherheitsberichte` from (online, with history).
* `docs/sicherheitsaudit.md`: procedure, check list according to CRA Annex I, submission; `sicherheit/audits/`; `SECURITY.md`.

## 0.3.0 (9.12.2026)

Who: Claude on behalf of Wolfgang Preier (contract 9.12.2026 22:08). What: receipt numbers, payment reference, seal services.

* Numbers 6 digits (`RE-2027-000001`), Migration 0004.
* `ppc-beleg`The number of the payment reference is the number of the payment reference number. B. `9382692027000001`; SQL functions `beleg.zahlungsreferenz`/`beleg.aus_zahlungsreferenz`; documentary `docs/zahlungsreferenz.md` and shop FAQ `oeffentlich/faq/`.
* `ppc-zeitstempel`: fetch and check fully RFC-3161 timestamp; `ppc-ledger zeitstempeln`; migration 0005 `journal.zeitstempel`.
* `ppc-worm`: S3 Object Lock COMPLIANCE with SigV4, never overwrite; `ppc-ledger worm-ablegen`.
* `ppc-signer dienst`: signing service on the network (protocol v1, HMAC per client, idempotent); `ppc-ledger` Uses it with `PPC_SIGNER_URL`.
* `ppc-netz`: common HTTP client (ureq, rustls with AWS-LC).
* Contracts SD-01 to SD-03 in `docs/schnittstellen/`, provisionally accepted by the ShopTest simulators; `ci/sim-test.sh` checks both sides and faults.
* `deny.toml`: License CDLA-Permissive-2.0 (webpki-roots) allowed.

## 0.2.1 (9.12.2026)

Who: Claude on behalf of Wolfgang Preier. What: Level 0, rest of module week 2.

* Migration 0003: `journal.export` and `journal.admin_aktion`, unchangeable, storage only together with the appropriate event.
* `ppc_db::protokoll`: Admin actions of stages 2 to 4 with confirmation and IT ticket (Ch. 41, chap. 48); exports.
* `ppc-ledger veroeffentlicht`: SEGEL_ENVIRONMENTAL WITH COMMIT or CREDIT WORLD target, repeatable without double booking.
* `ppc-ledger siegel-seite`: static page `/siegel/`.
* `betrieb/siegel-taeglich.sh` with systemd service and timer (02:15 Vienna time); facility in `docs/betrieb-siegel.md`.
* Smoke test extended by the daily run against a local Git repository.

## 0.2.0 (9.12.2026)

Who: Claude on behalf of Wolfgang Preier. What: Level 0, Module Week 2 (seal, number circles).

* `ppc-siegel`: Seal format v1, Ed25519 + ML-DSA-65 (AWS-LC), both signatures mandatory.
* `ppc-signer`: signing service with keys per purpose, connection check and protocol; CLI.
* `ppc-ledger siegeln` and `siegel-export`; Merkle-root about the document hashes.
* Migration 0002: `journal.siegel` with `journal.siegel_ablegen()`, scheme `beleg` with complete number circles.
* `ppc-verify siegel`: Test without shop with RustCrypto (`ed25519-dalek` 3, `ml-dsa`).
* Journal export with `doc_sha256`; Smoke test until seal test.
* `ed25519-dalek` 3 because of RUSTSEC-2026-0620 in `curve25519-dalek` 4.

## 0.1.2 (9.12.2026)

Who: Claude on behalf of Wolfgang Preier. What: Review after Week 1.

* `ppc-core journal-export`: Journal as JSON Lines for `ppc-verify kette` (Ch. 06 Level 4).
* Smoke test in `ci/db-test.sh`: migrate, book, export, check.
* `docs/sedat-kern.md`: Findings to sedat 0.2.14 and gaps SK-1 to SK-5.
* README and `docs/stufe-0.md` The Commission has already been informed of the results of the work carried out in the field of the environment.
* Confirmation of the 21 types `nur_information` (Wolfgang Preier, 9.12.2026).

## 0.1.1 (9.12.2026)

Who: Claude on behalf of Wolfgang Preier. What: Level 0, Week 1, TLS to the database.

* `ppc_db::verbindung`: TLS 1.3 with X25519MLKEM768 first, classic relapse only with switch and counted (ADR-30).
* `ppc-core migrieren` via the network only with TLS (`PPC_DATABASE_CA`).
* `ci/tls-zertifikate.sh`TLS tests in `ci/db-test.sh`, CI job against PostgreSQL 18 with OpenSSL 3.5.

## 0.1.0 (9.12.2026)

Who: Claude on behalf of Wolfgang Preier. What: Level 0, Module Week 1, first part (ShopPlan 1.0.20).

* Rust workspace with `ppc-uhr`, `ppc-journal`, `ppc-verify`, `ppc-db`, `ppc-core`, `ppc-ledger`.
* Hash contract v1 in Rust, SQL and (selected) in `ppc-verify`; 20 fixed test vectors `journal/vektoren-v1.json`.
* Migration 0001: roles, journal, type index, `journal.buchen()`, Protection triggers, DDL and DROP lock; reverse script.
* Database tests JOU-01, JOU-02, JOU-04, Idempotence, joint transaction.
* CI scripts independent of GitHub and GitHub workflow: format, clippy, tests, database tests, mystery search, cargo-deny, SBOM, reproducible build.
* `jiff` for `chrono` (RUSTSEC-2026-0543), Rust from 1.88 (RUSTSEC-2026-0385 in `ctutils`).
* The basic structure of the transparency side with `security.txt`.
