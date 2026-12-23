> English version · [German source](../../docs/belege.md)

# Documents (ppc-docgen)

Module week 3, work package AP-2 (ShopPlan ch. 08, 12, 17, 40; tests BEL-01, BEL-02, BEL-06, preliminary stage of BEL-07/08). Implementation: `crates/ppc-docgen`, template `vorlagen/belege/beleg.typ`, migration 0009, check `ci/belege-pruefen.sh`.

## Template 2 · 0.8.18 · Co-author OpenAI Codex

PPCShop uses ppcshop.at and rechnung@ppcshop.at. ShopLab test invoices and credit notes use the Sparkasse Baden IBAN from the private file ~/shoplab/secrets/sample-iban (0600). A missing or invalid value stops the test. Never commit this file. Public fixtures use a synthetic example. Austrian domestic documents omit the BIC, including the electronic payment fields. The discount date must be between issue and due date inclusive. An order confirmation shows the order total without payment data, reference or bank details. ShopLab sample PDFs never include a payment QR code.

## Template 3 · 0.8.29 · English documents

With `"sprache": "en"` in the document model, titles, labels, payment text, tax notes, dates and numbers appear in English, also in the e-invoice. Without it the document stays German and the stored model does not change. German documents look the same as with template 2, only the template identifier is new. Product texts, discount reasons and seller notes come from the data and are not translated. Which version of an English document is legally binding still has to be settled with the tax adviser.

## Procedure

1. From the order, claim or delivery, the shop builds a **document model** `beleg/1` (`ppc_docgen::modell::Beleg`, JSON). Amounts are whole cents, quantities thousandths, tax rates hundredths of a percent. There are no floating point numbers.
2. `ablage::ablegen` checks the calculation and the mandatory details **before** a number is assigned. A faulty document does not use up a number.
3. The document number comes from `beleg.naechste_nummer` (ppc-beleg, migration 0004) in the same transaction: without gaps per series and year, e.g. `RE-2027-000001`.
4. `erzeugen` calculates the totals, writes the e-invoice (XML), sets the PDF with Typst and checks that the visible text shows the same values as the XML (number, payment reference, net, tax, gross, amount payable, VAT ID).
5. The model, the PDF and the XML files are stored in `beleg.beleg` and `beleg.datei`, and an event is recorded in the journal. Its `doc_sha256` is the SHA-256 of the PDF, so the document is in the Merkle tree of the next daily seal.
6. `ppc-core belege-archivieren` stores files that have not been archived yet in WORM storage (S3 Object Lock, locked until the end of the seventh following year, SD-03) and notes this in `beleg.archiv`.

The stored model produces **the same PDF, byte for byte**, at any time (fixed fonts in the program, fixed document identifier derived from the number, date taken from the document date). `ablage::nachpruefen` compares this with the database and the journal.

## Document types

| Series | Type | Title in the PDF | Journal | Embedded e-invoice | Payment request |
|---|---|---|---|---|---|
| RE | Invoice | Rechnung | RECHNUNG_ERSTELLT | ebInterface 6.1 + Factur-X (CII EN 16931) | yes (EPC QR) |
| GU | Credit note | Gutschrift | GUTSCHRIFT_ERSTELLT | ebInterface 6.1 + Factur-X | no (paid out by PPC) |
| LS | Delivery note | Lieferschein | LIEFERSCHEIN_ERSTELLT (new) | – | no, without prices |
| AU | Order confirmation | Auftragsbestätigung | AUFTRAGSBESTAETIGUNG_ERSTELLT (new) | – | no |
| MA | Reminder | Zahlungserinnerung (level 1) or Mahnung | MAHNUNG_ERSTELLT | – | yes |
| AN | Quotation | Angebot | ANGEBOT_ERSTELLT | – | no |

The [payment reference](zahlungsreferenz.md) is omitted on the order confirmation.

**Peppol (UBL 2.1, BIS Billing 3.0)** is generated separately for invoices and credit notes (`ubl::erzeugen`) and is not embedded. It will later go to the access point.

## Files in the PDF

The PDF is **PDF/A-3b** and contains the following associated files (`AFRelationship /Alternative`, `text/xml`):

* `ebinterface.xml`: ebInterface 6.1 (Austria, also for federal authorities through the USP)
* `factur-x.xml`: UN/CEFACT CII D16B, profile EN 16931 (Factur-X/ZUGFeRD). The XMP metadata carry the Factur-X details (`fx:DocumentType INVOICE`, `ConformanceLevel EN 16931`) as a PDF/A extension schema.

## Calculation

* Per line, quantity × unit price, rounded commercially to cents (half a cent away from zero).
* Tax **per category and rate** from the sum of the lines, rounded once (EN 16931 BR-CO-17).
* Amount payable = gross − already paid (card, PayPal, advance payment). An early payment discount is printed as a note with date and amount and given in the XML as payment terms.
* Tax categories: S (standard/reduced rate), Z (0 %), AE (reverse charge), K (intra-Community supply), G (export). E (exempt) is rejected until the model has an exemption reason. The notes according to § 11 UStG and the VATEX codes come from the category.

## Mandatory details

`pflicht::pruefen` rejects an invoice or credit note if something is missing (§ 11 UStG): name and address of both parties, VAT ID of the seller, consecutive number, date, date or period of supply, quantity and description, net amount and tax per rate, VAT ID of the recipient from €10,000 gross and always for K and AE (then an EU country is mandatory), reference to the invoice for a credit note, mandate and creditor ID for a SEPA direct debit.

## Database (migration 0009)

* `beleg.beleg`: number, type, series, year, date, recipient, net/tax/gross/payable, payment reference, related document, model (jsonb), template (`beleg-3@<hash>`), journal event. CHECKs: the series matches the type, the year matches the number, gross = net + tax, credit note only with a related document; a trigger checks the payment reference against `beleg.zahlungsreferenz(nummer)`.
* `beleg.datei`: content (bytea) with `CHECK (sha256 = sha256(inhalt))`, a PDF starts with `%PDF-`.
* `beleg.archiv`: WORM key, version, retention period.
* All three are **immutable** (no UPDATE, DELETE or TRUNCATE, not even for `postgres`). `ppc_core` may SELECT and INSERT, `ppc_verify` only SELECT.
* New event types LIEFERSCHEIN_ERSTELLT, AUFTRAGSBESTAETIGUNG_ERSTELLT (`nur_information`). The reverse migration works only as long as there are no documents and no such events.

## Commands

```sh
cargo run -p ppc-docgen --example beispiele -- ziel/belege          # 16 sample documents (German and English)
PPC_DATABASE_URL=… cargo run -p ppc-core -- beleg-erzeugen beleg.json [beleg.pdf]
PPC_DATABASE_URL=… PPC_WORM_ENDPUNKT=… PPC_WORM_BUCKET=… PPC_WORM_SCHLUESSEL_ID=… \
  PPC_WORM_GEHEIMNIS=datei cargo run -p ppc-core -- belege-archivieren
ci/belege-pruefen.sh                                                # veraPDF, XSD, Schematron
```

## Tests

| Scenario | Test |
|---|---|
| BEL-01 Invoice numbers without gaps and unique with 50 parallel orders | `belege_db::bel_01_parallele_rechnungen_lueckenlos_und_eindeutig` (50 threads) |
| BEL-02 Invoice: PDF/A valid, mandatory details § 11 UStG, in the WORM archive, hash in the journal | `belege::bel_02_alle_belegarten_entstehen_als_pdf_a3`, `belege_db::bel_02_…`, `pflichtangaben_fehlen_kein_beleg`, `pflichtmangel_verbraucht_keine_nummer`, veraPDF in CI, WORM in the simulator test |
| BEL-03 to BEL-05 (mails, paper exception) | open, come with mail delivery (M-Con) |
| BEL-06 E-invoice to business customers: Factur-X and ebInterface embedded, content equal to the visible PDF | `belege::bel_06_…`, XSD ebInterface 6.1 and CII, Schematron EN 16931 in CI |
| BEL-07, BEL-08 Peppol (federal authorities, ecosio) | Preliminary stage: UBL is generated and checked against the schema, EN 16931 and Peppol BIS 3 (`belege::bel_07_…`, CI); transmission through ecosio is open |

In addition, without a scenario number of their own: tax and rounding (`steuer_je_satz_und_rundung`, `skonto_und_vorauszahlung`, unit tests in `rechnen`), immutability and re-checking (`belege_sind_unveraenderlich`, `gleiche_daten_gleiche_bytes`), reminder levels, intra-Community supply.

The CI (job `belege`) fetches veraPDF 1.28, Saxon-HE 12, the schemas and the rules (EN 16931 1.3.17, OpenPeppol 2026.11) in fixed versions from Maven Central (`ci/belege/pom.xml`). A counter-test (wrong amount payable) must be detected by BR-CO-16. The sample documents are then available as the CI artifact `belege`.

## Interpretations (confirmed)

Wolfgang Preier confirmed all ten interpretations on 16.12.2026 at 00:52.

1. **Design:** instead of a logo, the wordmark "PPC" with "Penguin Power Communication" is at the top right. A logo file is not in the repository and can replace it later. Accent colour dark blue `#1f4e79`, font Source Sans 3 (OFL 1.1, embedded in the program), address field according to DIN 5008 (window envelope), footer with company details, bank and VAT ID in three columns.
2. **Event types:** instead of a common BELEG_ERSTELLT, each document type has its own event (the four from migration 0001 plus two new ones). This keeps the type catalogue unambiguous for verification.
3. Outside sample mode, payment QR codes are limited to open invoices and reminders with bank transfer.
4. **VAT ID of the recipient** mandatory from €10,000 gross (§ 11 Abs. 1 Z 2 UStG) and always for intra-Community supplies and reverse charge. Exempt sales (category E) only once the model has an exemption reason.
5. **Reminders:** reminder fees and interest without VAT (damages). Level 1 is called "Zahlungserinnerung" (payment reminder), from level 2 "Mahnung" (formal reminder).
6. **Peppol:** UBL only if a customer order reference (BuyerReference) and a Peppol or e-mail endpoint are known; UBL is not embedded, only CII and ebInterface.
7. **Scenarios BEL-03 to BEL-05:** the original assignment was wrong: ShopPlan `tests/szenarien.md` already defines BEL-03 to BEL-05 (mails, paper exception). Corrected on 16.12.2026: the scenario numbers stay as in the plan; the checks of mandatory details, tax and immutability are listed without a number of their own under BEL-02 or as additions (table "Tests").
8. **Rust 1.92** for `ppc-docgen` and therefore for `ppc-core` (required by Typst 0.15); the other crates stay at 1.88. The CI builds with the current stable version anyway.
9. **Sample data:** real company details of PPC, but a sample IBAN (AT61 1904 3002 3457 3201) and invented customers. The real bank details come from the configuration.
10. **Security advisories:** two advisories for `quick-xml` (RUSTSEC-2026-0194/0195) come in through Typst → hayagriva → citationberg. The template does not use bibliographies or CSL files, and no foreign XML files reach Typst, therefore "not affected", re-check by 31.3.2027 (`sicherheit/bewertungen.toml`).

## Still open

* Delivery by mail (M-Con) and the Peppol access point.
* Agree the document number format with the tax adviser.
* Handover to accounting (ch. 12, waiting for O-01).
* Documents in further languages (at present German and English, [Languages](sprachen.md)).
