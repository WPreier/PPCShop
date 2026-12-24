> English version · [German source](../CHANGELOG.md)

# Changes

## 0.8.35 – 2026-12-24

Claude on behalf of Wolfgang Preier (instructions of 23.12.2026 on the interpretations of AP-5). Description: [customers and orders](docs/kunden-auftraege.md).

* New: product revision and check decision from CRADiPa per product and country. If the evidence is missing, expired or red, the item is blocked. Every order item stores revision, evidence and source.
* New: `ppc-core check-evidence` (`nachweise-pruefen`) for the daily comparison with CRADiPa, with open items for blocked and soon expiring products.
* New: highest limits per order (€2,000 on invoice, €5,000 online, 0.5 m³, 250 kg), more only by agreement.
* New: opening hours Monday to Thursday 9:00 to 17:00 without public holidays in Austria, Germany and Hungary. They apply to the approval deadline, new users and shipping.
* New: if a customer price is below the minimum surcharge, a warning and an IT ticket are created. The administration shows all open items after sign-in.
* **Note:** goods without evidence or without weight and dimensions can no longer be ordered on invoice. The ShopLab simulation is not affected.
* Migration 0025 with reverse script, new schema `betrieb`. A-AUF-01 to A-AUF-09, A-AUF-12 and TIC-01 to TIC-03 are confirmed, A-AUF-10, A-AUF-11, A-AUF-13 and A-AUF-14 are new.
* Service files and `publish_catalog.py` call `admin-0835` and `core-0835`. Not installed on the ShopLab server.
* Checks on GitHub: ShopTest and CRADiPa are private. The three jobs that need them read them with the repository secret `QUELLEN_LESEN` (read access only).

## 0.8.34 – 2026-12-23

Claude on behalf of Wolfgang Preier (instruction of 9.12.2026, work package AP-4). Connection to the IT ticket system. Contract and setup: [ticket system](docs/schnittstellen/ticketsystem.md).

* New: `ppc-core send-tickets` creates an IT ticket for every open item and closes it automatically as done once the decision is made in the shop.
* If a ticket is closed without a decision in the shop, the shop reopens it or creates exactly one follow-up ticket.
* A lost answer creates no second ticket. During an outage the queue is kept and caught up later.
* New: `ppc-core receive-tickets` accepts signed notifications, as a separate process with the database role `ppc_ticket`.
* New: `ppc-core check-ticket-system`. `ppc-core open-items` shows IT ticket ID, link, status, latest error and question.
* Migration 0024 with reverse script.
* Service files and `publish_catalog.py` call `admin-0834` and `core-0834`.
* Tested against `ticket-sim` from ShopTest 0.4.0 (`ci/ticket-test.sh`), not yet against the real ticket system. Not installed on the ShopLab server.

## 0.8.33 – 2026-12-23

Claude on behalf of Wolfgang Preier. Customers and orders on invoice (AP-5): data model and processes without a web interface ([customers and orders](docs/kunden-auftraege.md)).

* New `ppc-kunde`: account for a company or a private person, users with role, approval right and monthly budget, addresses, customer conditions, lock and deletion request according to ch. 39.
* New `ppc-auftrag`: checkout state with checksum, order with fixed price and reservation, order limit €1,000, approval by company and PPC, immediate acceptance, withdrawal, cancellation and deadlines.
* Migration 0023 with the schemas `kunde`, `kunde_gesperrt` and `auftrag`, customer conditions and the number series `BE`. Rolling back is refused as soon as there are customers or orders.
* New command `ppc-core expire-orders` (`bestellungen-ablaufen`).
* `ppc-lager`: read and extend the reservations of a process.
* Service files and `publish_catalog.py` now call `admin-0833` and `core-0833`. This version has not been installed on the server yet.
* The ShopLab simulation is unchanged. Nine interpretations are waiting for confirmation.

## Documentation for 0.8.32 (23.12.2026)

Claude on behalf of Wolfgang Preier. Corrected the instructions "Installing a new version" after 0.8.32 was installed on the ShopLab server: paths for building, database backup in a script, program name of `shoplab-admin`, timer during the exchange. No new program version.

## 0.8.32 – 2026-12-23

Claude on behalf of Wolfgang Preier. Documentation in German and English, one version number everywhere for the server.

* English documentation: README, change log and almost all documents translated again. The previous machine translation contained unreadable passages, wrong event names, commands and paths.
* New: instructions "Installing a new version" for the ShopLab server ([ShopLab](docs/shoplab.md#installing-a-new-version)) with file list, check and rollback.
* Corrected: the first admin account is created with `ppc-admin bootstrap`. The documentation still named the old command `einrichten`.
* Corrected 15 unreadable comments in the program code.
* Service files and `publish_catalog.py` now call `admin-0832` and `core-0832`.
* Program behaviour, database, journal and seals are unchanged.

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

Co-author OpenAI Codex. Migration 0011, account management, locking and notifications. Administration in German and English, shop with 24 languages, light and dark. English documentation as a machine translation for review.

## 0.8.10 (20.12.2026) · Accounts and passkeys

Co-author: OpenAI Codex. Internal accounts, requests, confirmation link, cancellation and execution. Level 4 remains mandatory.

## 0.8.9 (20.12.2026) · Internal administration

Co-author: OpenAI Codex. Passkey enrolment and sign-in, product list and single CSV drafts with a preview. The admin interface remains separate from the public shop.

## 0.8.8 (20.12.2026) · ShopLab

Co-author: OpenAI Codex. Static test catalogue, cart, invoice preview, browser test for mobile and desktop, TLS operation and M-Con test with signature version 2. No real order. See [ShopLab](docs/shoplab.md).

## 0.8.7 (17.12.2026) · PPC-Seals

Co-author: OpenAI Codex. Internal interface SD-10 and isolated contract test. No real transmission. Mumo is possible if it is available and permitted for use in the EU.

## 0.8.6 (17.12.2026) · AP-10 and CSV samples

Co-author: OpenAI Codex. Asynchronous handover to a fixed core pool, time limits for PostgreSQL and HTTP, overload and restart tests. CSV templates for field mapping. No proof of production readiness. Details in docs/ap10.md.

## 0.8.5 (16.12.2026) · Consistency check with ShopPlan 1.0.37

Co-author: OpenAI Codex. Added the documentation state c37ebfa for 1.0.35. Updated contract IF-11, approval status, test references and phase acceptance. No change to the Rust logic.

## 0.8.4 (16.12.2026): Documentation according to ShopPlan 1.0.34

Who: Claude on behalf of Wolfgang Preier (decision O-108 by card, 16.12.2026, 17:40: company credit cards through Stripe as well). What: only `docs/abnahme.md`, README, `docs/stufe-0.md` and the version number; no program code. Phase 2 uses `pay-stripe` instead of `pay-mpay24`.

## 0.8.3 (16.12.2026): Documentation according to ShopPlan 1.0.33

Who: Claude on behalf of Wolfgang Preier (answers of 16.12.2026 to the review of the Codex revision: "merge everything into main"). What: only documentation and version number, no program code.

* `docs/abnahme.md` changed: no manual test records, every scenario ID gets an automatic test, coverage report through `ShopPlan/tests/abdeckung.mjs`, report to Wolfgang only on deviations. Payments by sales phase (ShopPlan 53, version 1.0.33). SD-06: reporting channel by 11.12.2027.
* README and `docs/stufe-0.md`: version 0.8.3 and reference to ShopPlan 1.0.33 (after merging PR 17 and 18 they still said 0.8.1 and plan 1.0.20).
* The entry "Documentation for 0.8.1" (PR 18, Codex) had no version of its own; it became part of 0.8.3 and is listed below at its place in time.

## 0.8.2 (16.12.2026): CI job for documents made robust

Who: Claude (fix after a red CI job on main d85b878; rule by Wolfgang Preier: report and fix errors in all repositories). What: only `ci/belege-pruefen.sh`, no program code.

* Maven now calls `maven-dependency-plugin` with its full name in the proven version 3.8.1 instead of the short form `dependency:`. Cause of the error: Maven resolves the short form to the latest version 3.11.0, whose JAR `repo.maven.apache.org` did not deliver to the GitHub runners (404), although the metadata already name it. In the CI this failed three times ("No plugin found for prefix 'dependency'"), and so did a first attempt with 3.11.0 fixed. The actual cause according to the third CI run: `repo.maven.apache.org` throttles the GitHub runners (HTTP 429). The script therefore now downloads through the public Google mirror of Maven Central (`ci/belege/settings.xml`) with strict checksum verification (`-C`). In addition up to three attempts, from the second one with `-U`.
* The cache of the checking tools is now valid by checksum of `pom.xml` instead of file time. Until now `pom.xml` was newer than the cache after every fresh checkout, so the cache had no effect in the CI.

## Documentation for 0.8.1 (16.12.2026)

Co-author: OpenAI Codex. Updated the status overview and linked the acceptance tasks to ShopPlan 1.0.31. No new binary version.

## 0.8.1 (16.12.2026): Interpretations confirmed

Who: Claude on behalf of Wolfgang Preier (confirmation 16.12.2026, 00:52: all ten interpretations on documents and A-ADM-01 to A-ADM-07 "ok", "please update the plan, document everything"). What: only documentation, no code changed.

* `docs/belege.md`: interpretations 1 to 10 marked as confirmed (design with wordmark, colour and font; own event types; payment reference on every document; VAT ID limit; reminder levels; Peppol; BEL-03 to BEL-05; Rust 1.92; sample data; quick-xml assessment).
* `docs/admin-api.md`: interpretations A-ADM-01 to A-ADM-07 marked as confirmed.
* `docs/belege.md`, tests: corrected the assignment of the scenarios. ShopPlan already defines BEL-03 to BEL-05 as mail scenarios; they stay open until mail delivery, BEL-07/08 (Peppol through ecosio) are built only as a preliminary stage (UBL generated and checked). Interpretation 7 corrected accordingly.
* `docs/stufe-0.md`: module week 3 (documents) entered as built in 0.8.0, confirmations noted.

## 0.8.0 (15.12.2026): AP-2 documents

Who: Claude on behalf of Wolfgang Preier (approval of work packages AP-0 to AP-9, 11.12.2026 23:07; merge approved 15.12.2026 23:33). What: work package AP-2, module week 3 documents (ShopPlan ch. 08, 12, 17, 40; BEL-01 to BEL-07).

* New crate `ppc-docgen`: document model `beleg/1` (cents, thousandths, no floating point numbers), invoice with tax per category and rate, mandatory details according to § 11 UStG, e-invoice ebInterface 6.1 and Factur-X (CII D16B, EN 16931) embedded in PDF/A-3b, Peppol BIS Billing 3.0 (UBL 2.1) separately, EPC QR code with the payment reference, Typst template for invoice, credit note, delivery note, order confirmation, reminder and quotation; the same data produce the same PDF byte for byte; stored with a number from `ppc-beleg`, hash in the journal and WORM archive.
* Migration 0009: tables `beleg.beleg`, `beleg.datei`, `beleg.archiv`, immutable (no UPDATE, DELETE, TRUNCATE), check of hash, payment reference and totals in the database; event types LIEFERSCHEIN_ERSTELLT and AUFTRAGSBESTAETIGUNG_ERSTELLT.
* `ppc-core beleg-erzeugen` and `belege-archivieren`.
* `ci/belege-pruefen.sh` and CI job `belege`: veraPDF (PDF/A-3b), XML schema ebInterface/CII/UBL, Schematron EN 16931 and Peppol with a counter-test; smoke test against the WORM simulator extended.
* Tests: 11 without and 5 with a database (including 50 parallel invoices without gaps).
* Documentation `docs/belege.md` with ten interpretations (including design without a logo, colour, font).
* New dependencies: Typst 0.15.1 (Apache-2.0, needs Rust 1.92 for this crate), qrcodegen 1.8 (MIT), font Source Sans 3 (OFL 1.1); for tests only lopdf 0.48 and roxmltree. Two advisories for quick-xml through Typst assessed: not affected.

## 0.7.0 (15.12.2026): AP-3 admin API core

Who: Claude on behalf of Wolfgang Preier (approval of work packages AP-0 to AP-9 on 11.12.2026, 23:07; WebAuthn basis "own verification on aws-lc-rs" on 11.12.2026, 23:21). When: 11./12.12.2026, merge approved by Wolfgang on 15.12.2026, 22:33. What: module week 5, part a (ShopPlan ch. 13, 14, 41 §4 / O-82, 48 §2.3, O-30).

* New crate and program `ppc-admin`: sign-in with a passkey (WebAuthn Level 3, ES256/EdDSA/RS256, UV mandatory, counter check), own slim verification on AWS-LC with a strict CBOR reader; sessions (idle limit 30 min, at most 12 h, token stored only as SHA-256); four admin levels with a highest level per account; level 3 with individual confirmation (bound to path and body) or an approval session of 15 min; level 4 as an operation with display on the second device, hardware key and 24 h waiting period; office network only; machine access with protocol v1 (`PPC-ADMIN-v1`) read-only; block after 5 failed attempts; every writing action as ADMIN_AKTION with reason and IT ticket ID.
* First access `ppc-admin einrichten <konto> <name>` through the server console, only as long as no valid passkey exists.
* Migration 0010 (reserved for AP-3): schema `admin` (accounts, passkeys, enrolment codes, sessions, challenges, operations, notifications, sign-in log), event type `ADMIN_PASSKEY_REGISTRIERT`, confirmation `server_konsole` in `journal.admin_aktion` only for `admin.einrichten`; no DELETE; reverse migration only without accounts. 0009 stays free for AP-2.
* `ppc-db`: `Bestaetigung::ServerKonsole`.
* Tests: 11 unit tests (CBOR according to RFC 8949, base64url, WebAuthn, networks, levels, random input), database test ADM-01 with a software authenticator, permissions of `ppc_verify`; smoke test `ppc-admin einrichten`; existing reverse migration tests extended by 0010.
* Documentation `docs/admin-api.md` with OpenAPI and seven interpretations A-ADM-01 to A-ADM-07 for confirmation (including no MDS3 check of the attestation, TLS in front of the service still open).
* No new external dependencies (`cargo deny` green).

## 0.6.0 (11.12.2026)

Who: Claude on behalf of Wolfgang Preier ("continue with the plan", 10.12.2026 23:38). What: module week 4, second part: compatibility check, warehouses, open items (ShopPlan ch. 05, 07, 38, 47 G-04, 48 §2 and §3).

* New crate `ppc-kompat` (without a database): attribute templates for 14 categories (SV-11) and rule engine with "fits", "does not fit" or "unknown" and a reason: socket, memory type, form and clock rate, slots, maximum memory, form factor, graphics card length, power supply output (75 W base load, 20 % reserve), drive bays, ports (Thunderbolt ⊇ USB-C), operating system. KOM-01 and KOM-02.
* New crate `ppc-aufgabe`: page "Offene Punkte" (open items, ch. 48 §2) with the catalogue of types as an enumeration, numbers `OP-<Jahr>-<laufend>`, at most one open item per type and reference, postponing, completion with duration and IT ticket ID, queue to the ticket system.
* New crate `ppc-lager`: stock rule per product and warehouse (minimum stock or "external is enough"), availability K-07, storage locations, stock, goods receipt (also for an order), stock correction and stock rule as a level 2 admin action, transfer with transit (LAG-01), reservations with expiry and fixed allocations (G-04), expiry run, open item "below minimum stock" with a reorder proposal, confirmation creates a supplier order (no automatic reordering, O-101).
* `ppc-katalog`: type of product (goods, service, subscription, package), category and attributes (`kompat`), goods can be published only with a stock rule for every sales warehouse (ch. 48 §3.1), open item "price approval" for every price proposal (A-26) including the IT ticket ID on approval.
* Migration 0008: schemas `lager` and `aufgabe`, table `einkauf.bestellung`, columns `art`, `kategorie`, `merkmale` (GIN index) in `katalog.artikel`, warehouse `pilgersdorf`; 4 new event types; no DELETE; reverse migration only without warehouse, attribute and task data.
* `ppc-core reservierungen-ablaufen`, `offene-punkte`, `aufgabentypen`; `preise-berechnen` then refreshes the reorder proposals.
* Tests: 14 new unit tests, 4 new database tests (K-07, RF-29, G-04, LAG-01, KOM-01/02, minimum stock, reorder, permissions), the price approval test checks the open items; smoke test extended.
* Documentation `docs/lager-kompat.md` with interpretations (power supply reserve, delivery range, minimum stock item only if not already ordered).
* No new external dependencies; security report GRÜN (green).

## 0.5.1 (10.12.2026)

Who: Claude on behalf of Wolfgang Preier (decision 10.12.2026, 22:21: "The rounding is ok. Price jump max. 20 %, otherwise there must be a manual approval."). What: protection rule.

* `ppc_preis::schutz::Schwellen::default().sprung` from 30 % to 20 %: a price that deviates by more than 20 % from the current price (up or down) is never published automatically but always submitted for approval as a proposal with the reason "Preissprung" (price jump).
* New test `sprungschwelle_20_prozent` (exactly 20 % is no jump, +25 % and −21 % are).
* Documentation `docs/katalog-preis.md`: jump threshold 20 %; rounding to `…,90` for accessories confirmed (own product group with `komma90`).

## 0.5.0 (10.12.2026)

Who: Claude on behalf of Wolfgang Preier ("Yes, please start", 10.12.2026 21:54, with catalogue and prices). What: module week 4 catalogue and prices (ShopPlan ch. 07, 35 SV-09, 47 A-25/A-26, 48 §4), quantities 1000 products with up to 10 images each and one 3D view, up to 10 price updates per day.

* New crate `ppc-preis` (without a database, integers): pricing from effective purchase price → cost price → list price with markup, product and group discount, minimum markup and rounding (`…9,90`, `…,90` or cents per group); final price at checkout in a fixed order (volume price from 11 pieces, highest customer discount, promotion, minimum markup, payment method; no surcharge for a payment method); 30-day lowest price (§ 9a PrAG); protection rule ±5 % against the reference price with a jump threshold of 30 %; O-94 after 24 h; supplier selection by category, date and price (O-99).
* New crate `ppc-katalog`: products, manufacturers (GPSR Art. 19, actor for CRADiPa through `ppc-cradipa`), groups; media with format recognition from the bytes (AVIF, WebP, JPEG, PNG, GLB 2.0), stored by content address; price lists as CSV with a format per supplier and plausibility check (whole run rejected on errors or a much smaller file); price runs with publication or proposal; approval and rejection only with admin level 3 and IT ticket; program `ppc-feed`.
* Migration 0007: schemas `katalog`, `einkauf`, `preis`; new role `ppc_feed` (staging only); 8 new event types (`nur_information`); limits for images, 3D view and volume prices in the database; `NOTIFY ppc_preis` on every price change; reverse migration only without catalogue and price events.
* `ppc-core preise-berechnen <lieferant>` and `ppc-core preisfristen`.
* Tests: 29 new unit tests, 7 database tests (IMP-01 to IMP-03, PRE-01, A-25, A-26, O-94, roles, media, quantities 1000 × 10 with chain verification), smoke test extended by `ppc-feed`.
* Documentation `docs/katalog-preis.md` with interpretations (IMP-02, PRE-01, jump threshold) and what is still open in week 4.
* New dependency `csv` 1.4 (BurntSushi, MIT/Unlicense); security report GRÜN (green).

## 0.4.1 (10.12.2026)

Who: Claude on behalf of Wolfgang Preier ("please continue", 10.12.2026 02:30). What: SD-08 way 1, every piece of CRADiPa evidence goes into the journal and therefore into the daily seal (ShopPlan ch. 50 §7 step 4).

* Migration 0006: event types `COMPLIANCE_GEPRUEFT`, `VERPACKUNG_BEWERTET`, `EPR_GEBUCHT`, `EPR_MONATSBELEG`, `MELDUNG_ENTWURF`, `MELDUNG_ABGESCHICKT`, `NACHWEIS_ERFASST`, all `nur_information`; reverse migration only without such events.
* `ppc_cradipa::journal`: posting requests with a canonical payload without floating point, evidence hashes in `doc_sha256`, `event_id` as UUID v5 (same evidence = no second event).
* A database test records a real `COMPLIANCE_GEPRUEFT` as `ppc_core` and checks repetition and the block on the reverse migration.
* Contract `docs/schnittstellen/cradipa.md` version 2 (§7 table of events).

## 0.4.0 (10.12.2026)

Who: Claude on behalf of Wolfgang Preier (assignment 10.12.2026, 01:34: include CRADiPa through an interface, no duplicate development; decisions O-104 to O-106, approval 02:00). What: connection of CRADiPa (ShopPlan ch. 50).

* New crate `ppc-cradipa`: data envelope CCE v0.1 (lossless against the 5 reference vectors of CRADiPa), mapping of shop products → CCE, CCE hash v1 for journal and seals, client for `cradipa-edge` with HMAC v1 (SD-04 product data and traffic light, SD-05 PPWR and EPR, SD-06 monitoring and ENISA draft, SD-07 passport), repetition with waiting time, fallback to the last stored passport, catalogue API `GET /api/v1/compliance/katalog` with authentication check and `etag`.
* Contract `docs/schnittstellen/cradipa.md` (version 1, valid according to O-105) with a test vector for authentication.
* `ppc-signer::protokoll::signierzeile_fuer`: signing line with a separate protocol identifier per service (`PPC-CRADIPA-v1`); SD-01 unchanged.
* `ci/cradipa-test.sh` and CI job `cradipa`: builds the real CRADiPa at a fixed commit (245668c) and plays through the contract.
* New findings on CRADiPa: CR-08 (EPR record without idempotency, double the weight on repetition; the shop therefore never repeats it), CR-09 (PPWR response without volumes).

## 0.3.2 (10.12.2026)

Who: Claude on behalf of Wolfgang Preier (decision 10.12.2026, 01:26: only FLOSS/fund instead of NLnet). What: funding details.

* `.well-known/funding-manifest-urls`: refers to the shared funding manifest `funding.json` in the repository ppc-sealservice; this repository is entered there as the project "PPCShop PQ-Journal".

## 0.3.1 (9.12.2026)

Who: Claude on behalf of Wolfgang Preier (9.12.2026, 23:42: security audit and regular security report according to the CRA, stored online).

* `ci/sicherheitsbericht.sh`: security report (Markdown + JSON) with a traffic light from cargo deny, number of components, secret scan and own assessments (`sicherheit/bewertungen.toml`, like VEX).
* Workflow `Sicherheitsbericht`: weekly, after every merge and manually; stores every report on the branch `sicherheitsberichte` (online, with history).
* `docs/sicherheitsaudit.md`: procedure, checklist according to CRA Annex I, template; `sicherheit/audits/`; `SECURITY.md`.

## 0.3.0 (9.12.2026)

Who: Claude on behalf of Wolfgang Preier (assignment 9.12.2026 22:08). What: document numbers, payment reference, seal services.

* 6-digit document numbers (`RE-2027-000001`), migration 0004.
* `ppc-beleg`: numeric payment reference with check digits according to ISO 7064 MOD 97-10 (like the IBAN), e.g. `9382692027000001`; SQL functions `beleg.zahlungsreferenz`/`beleg.aus_zahlungsreferenz`; documentation `docs/zahlungsreferenz.md` and shop FAQ `oeffentlich/faq/`.
* `ppc-zeitstempel`: fetch and fully verify RFC 3161 timestamps; `ppc-ledger zeitstempeln`; migration 0005 `journal.zeitstempel`.
* `ppc-worm`: S3 Object Lock COMPLIANCE with SigV4, never overwrite; `ppc-ledger worm-ablegen`.
* `ppc-signer dienst`: signing service over the network (protocol v1, HMAC per client, idempotent); `ppc-ledger` uses it with `PPC_SIGNER_URL`.
* `ppc-netz`: shared HTTP client (ureq, rustls with AWS-LC).
* Contracts SD-01 to SD-03 in `docs/schnittstellen/`, provisionally accepted by the ShopTest simulators; `ci/sim-test.sh` checks both sides including faults.
* `deny.toml`: licence CDLA-Permissive-2.0 (webpki-roots) permitted.

## 0.2.1 (9.12.2026)

Who: Claude on behalf of Wolfgang Preier. What: stage 0, rest of module week 2.

* Migration 0003: `journal.export` and `journal.admin_aktion`, immutable, stored only together with the matching event.
* `ppc_db::protokoll`: admin actions of levels 2 to 4 with confirmation and IT ticket (ch. 41, ch. 48); exports.
* `ppc-ledger veroeffentlicht`: SIEGEL_VEROEFFENTLICHT with commit or WORM target, repeatable without recording twice.
* `ppc-ledger siegel-seite`: static page `/siegel/`.
* `betrieb/siegel-taeglich.sh` with systemd service and timer (02:15 Vienna time); setup in `docs/betrieb-siegel.md`.
* Smoke test extended by the daily run against a local Git repository.

## 0.2.0 (9.12.2026)

Who: Claude on behalf of Wolfgang Preier. What: stage 0, module week 2 (seals, number series).

* `ppc-siegel`: seal format v1, Ed25519 + ML-DSA-65 (AWS-LC), both signatures mandatory.
* `ppc-signer`: signing service with keys per purpose, continuity check and log; CLI.
* `ppc-ledger siegeln` and `siegel-export`; Merkle root over the document hashes.
* Migration 0002: `journal.siegel` with `journal.siegel_ablegen()`, schema `beleg` with number series without gaps.
* `ppc-verify siegel`: verification without the shop, with RustCrypto (`ed25519-dalek` 3, `ml-dsa`).
* Journal export with `doc_sha256`; smoke test up to seal verification.
* `ed25519-dalek` 3 because of RUSTSEC-2026-0620 in `curve25519-dalek` 4.

## 0.1.2 (9.12.2026)

Who: Claude on behalf of Wolfgang Preier. What: review after week 1.

* `ppc-core journal-export`: journal as JSON Lines for `ppc-verify kette` (ch. 06 level 4).
* Smoke test in `ci/db-test.sh`: migrate, record, export, verify.
* `docs/sedat-kern.md`: findings on sedat 0.2.14 and gaps SK-1 to SK-5.
* README and `docs/stufe-0.md` brought up to date (ch. 05 already names PostgreSQL 18; tests on 16 and 18).
* Confirmation of the 21 types `nur_information` (Wolfgang Preier, 9.12.2026).

## 0.1.1 (9.12.2026)

Who: Claude on behalf of Wolfgang Preier. What: stage 0, week 1, TLS to the database.

* `ppc_db::verbindung`: TLS 1.3 with X25519MLKEM768 first, classical fallback only with a switch and counted (ADR-30).
* `ppc-core migrieren` over the network only with TLS (`PPC_DATABASE_CA`).
* `ci/tls-zertifikate.sh`, TLS tests in `ci/db-test.sh`, CI job against PostgreSQL 18 with OpenSSL 3.5.

## 0.1.0 (9.12.2026)

Who: Claude on behalf of Wolfgang Preier. What: stage 0, module week 1, first part (ShopPlan 1.0.20).

* Rust workspace with `ppc-uhr`, `ppc-journal`, `ppc-verify`, `ppc-db`, `ppc-core`, `ppc-ledger`.
* Hash contract v1 in Rust, SQL and (written separately) in `ppc-verify`; 20 fixed test vectors `journal/vektoren-v1.json`.
* Migration 0001: roles, journal, type directory, `journal.buchen()`, protection triggers, DDL and DROP lock; reverse script.
* Database tests JOU-01, JOU-02, JOU-04, idempotency, shared transaction.
* CI scripts independent of GitHub and a GitHub workflow: format, Clippy, tests, database tests, secret scan, cargo-deny, SBOM, reproducible build.
* `jiff` instead of `chrono` (RUSTSEC-2026-0543), Rust from 1.88 (RUSTSEC-2026-0385 in `ctutils`).
* Basic framework of the transparency page with `security.txt`.
