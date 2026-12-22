> English machine translation for review · Co-author OpenAI Codex · [German source](../../docs/belege.md)

# Substances (ppc-docgen)

Module week 3, Work package AP-2 (ShopPlan chap. 08, 12, 17, 40; tests BEL-01, BEL-02, BEL-06, preliminary stage BEL-07/08). Implementation: `crates/ppc-docgen`, template `vorlagen/belege/beleg.typ`, Migration 0009, audit `ci/belege-pruefen.sh`.

## Template 2 · 0.8.18 · Co-author OpenAI Codex

PPCShop uses ppcshop.at and rechnung@ppcshop.at. ShopLab test invoices and credit notes use the Sparkasse Baden IBAN from the private file ~/shoplab/secrets/sample-iban (0600). A missing or invalid value stops the test. Never commit this file. Public fixtures use a synthetic example. Austrian domestic documents omit the BIC, including the electronic payment fields. The discount date must be between issue and due date inclusive. An order confirmation shows the order total without payment data, reference or bank details. ShopLab sample PDFs never include a payment QR code.

## Template 3 · 0.8.29 · English documents

With `"sprache": "en"` in the document model, titles, labels, payment text, tax notes, dates and numbers appear in English, also in the e-invoice. Without it the document stays German and the stored model does not change. German documents look the same as with template 2, only the template identifier is new. Product texts, discount reasons and seller notes come from the data and are not translated. Which version of an English document is legally binding still has to be settled with the tax adviser.

## Procedure

1. The shop builds up from order, demand or delivery **Model of evidence** `beleg/1` (`ppc_docgen::modell::Beleg`, JSON). Amounts are whole cents, quantities thousandths, tax rates hundredths of a percent. There are no floating point numbers.
2. `ablage::ablegen` Checks invoice and mandatory information **before** the numbering. A faulty receipt does not use a number.
3. The document number is from `beleg.naechste_nummer` (ppc-document, migration 0004) in the same transaction: complete per circle and year, e.g. B. `RE-2027-000001`.
4. `erzeugen` calculates the sums, writes the e-bill (XML), sets the PDF with Typest and checks that the visible text shows the same values as the XML (number, payment reference, net, tax, gross, amount of payment, UID).
5. Model, PDF and XML files are available in `beleg.beleg` and `beleg.datei` and booked an event into the journal. To be `doc_sha256` is the SHA-256 of the PDF, so the document is in the Merkle tree of the next day seal.
6. `ppc-core belege-archivieren` stores unarchived files in the WORLD memory (S3 Object Lock, lock up until the end of the seventh consecutive year, SD-03) and records this in `beleg.archiv`.

The stored model is returned at any time **same PDF, byte for byte** (fixed fonts in the program, fixed document identifier from the number, date from the document's date). `ablage::nachpruefen` compares this with database and journal.

## Types of evidence

| Circle | Art | Title in PDF | Journal | E-bill embedded | Call for payment |
|---|---|---|---|---|---|
| RE | Invoice | Invoice | RECHNUNG_ERSTELLT | ebInterface 6.1 + Factur-X (CII EN 16931) | ja (EPC-QR) |
| GU | Credit | Credit | GUTSCHRIFT_ERSTELLT | ebInterface 6.1 + Factur-X | No (payment by PPC) |
| LS | Delivery note | Delivery note | DELIVERY CERTIFICATE (new) | – | No, no prices |
| AU | Order confirmation | Order confirmation | CONTRACTING REQUEST (new) | – | No |
| MA | Warning | The following are the following: Warning | MAHNUNG_ERSTELLT | – | ja |
| AN | Offer | Offer | ANGEBOT_ERSTELLT | – | No |

[Payment reference](zahlungsreferenz.md) is not displayed on order confirmations.

**Peppol (UBL 2.1, BIS Billing 3.0)** is produced separately for invoice and credit (`ubl::erzeugen`) and not embedded. It's going to the access point later.

## Files in PDF

The PDF is **PDF/A-3b** and contains as associated files (`AFRelationship /Alternative`, `text/xml`):

* `ebinterface.xml`: ebInterface 6.1 (Austria, also for the federal government via the USP)
* `factur-x.xml`: UN/CEFACT CII D16B, profile EN 16931 (Factur-X/ZUGFeRD). The XMP metadata shall bear the factur X data (`fx:DocumentType INVOICE`, `ConformanceLevel EN 16931`) as PDF/A extension scheme.

## Computing

* Per line, the quantity × unit price, rounded to cents (half a cent from zero).
* Tax payable by: **per category and rate** from the sum of the rows, once rounded (EN 16931 BR-CO-17).
* Amount of payment = gross − already paid (card, PayPal, advance payment). Discount is printed as a note with date and amount and specified in XML as a payment condition.
* Tax categories: S (normal/reduced rate), Z (0%), AE (reverse charge), K (ig. The EU-15 is the largest producer of goods in the world. E (tax-free) is rejected until the model has a reason for exemption. Notes according to § 11 UStG and VATEX codes are from the category.

## Mandatory

`pflicht::pruefen` rejects if something is missing in the case of an invoice or credit (§ 11 VATG): name and address of both sides, seller's UID, consecutive number, date, date or period of performance, quantity and designation, fee and tax per rate, recipient's UID from €10,000 gross and always with K and AE (then EU country obligation), reference to the invoice with the credit, mandate and creditor ID with SEPA direct debit.

## Database (migration 0009)

* `beleg.beleg`: number, type, circle, year, date, recipient, net/tax/gross/payable, payment reference, reference, model (jsonb), template (`beleg-3@<hash>`), Journal Event. CHECKs: Circle fits the type, year to number, gross = net + tax, credit only with reference; trigger checks the payment reference against `beleg.zahlungsreferenz(nummer)`.
* `beleg.datei`: Content (bytea) with `CHECK (sha256 = sha256(inhalt))`, PDF starts with `%PDF-`.
* `beleg.archiv`: WORM key, version, lockdown period.
* All three are **Invariable** (no UPDATE, DELETE, TRUNCATE, also for `postgres`). `ppc_core` SELECT and INSERT may: `ppc_verify` only SELECT.
* New event types DELIVERY CERTIFICATE, ORDERS ORDERS (`nur_information`). Decommissioning only as long as there is no evidence and no such events.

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
| BEL-01 Invoice numbers are complete and unambiguous with 50 parallel orders | `belege_db::bel_01_parallele_rechnungen_lueckenlos_und_eindeutig` (50 threads) |
| BEL-02 Invoice: PDF/A valid, mandatory information § 11 UStG, in the WORLD archive, hash in the journal | `belege::bel_02_alle_belegarten_entstehen_als_pdf_a3`, `belege_db::bel_02_…`, `pflichtangaben_fehlen_kein_beleg`, `pflichtmangel_verbraucht_keine_nummer`, veraPDF in CI, WORLD in simulator test |
| BEL-03 to BEL-05 (mails, paper exception) | open, come with the mail delivery (M-Con) |
| BEL-06 E-Invoice to corporate customers: Factur-X and ebInterface embedded, content equal to visible PDF | `belege::bel_06_…`, XSD ebInterface 6.1 and CII, Schematron EN 16931 in CI |
| BEL-07, BEL-08 Peppol (Bund, ecosio) | Pre-stage: UBL is produced and tested against scheme, EN 16931 and Peppol BIS 3 (`belege::bel_07_…`, CI); transmission via ecosio open |

In addition, without own scenario number: tax and rounding (`steuer_je_satz_und_rundung`, `skonto_und_vorauszahlung`, unit tests in `rechnen`), immutability and verification (`belege_sind_unveraenderlich`, `gleiche_daten_gleiche_bytes`), M.E. Delivery.

Die CI (Job `belege`) veraPDF 1.28, Saxon-HE 12, the schematics and the rules (EN 16931 1.3.17, OpenPeppol 2026.11) in fixed versions from Maven Central (`ci/belege/pom.xml`). A countertest (false amount) must be detected by BR-CO-16. The example documents are then as CI artifact `belege` Ready.

## Designs (confirmed)

Wolfgang Preier confirmed all ten interpretations on 16.12.2026 at 00:52.

1. **Design:** Instead of a logo, the word mark "PPC" stands on the top right with "Penguin Power Communication". A logo file is not in the repository and can be replaced later. accent color dark blue `#1f4e79`, font source Sans 3 (OFL 1.1, embedded in the program), address field according to DIN 5008 (window envelope), footer with company details, bank and UID in three columns.
2. **Event types:** Instead of a joint BELEG_STALLS, each type of evidence has its own event (the four from migration 0001 plus two new ones). This makes the type catalog clear for testing.
3. Payment QR codes are restricted to open invoices and reminders paid by bank transfer outside sample mode.
4. **UID of the recipient** from € 10,000 gross obligation (§ 11 para. 1 Z 2 UStG) and always at ig. Delivery and reverse charge. Tax-free transactions (category E) only with a reason for exemption in the model.
5. **Warning:** Interest and other interest excluding VAT (indemnity). Stage 1 means "payment reminder", from stage 2 "remind".
6. **Peppol:** UBL only if a customer's order mark (BuyerReference) and a Peppol or E-mail endpoint are known; UBL is not embedded, only CII and ebInterface.
7. **Scenarios BEL-03 to BEL-05:** The original assignment was wrongly justified: ShopPlan `tests/szenarien.md` already sets BEL-03 to BEL-05 (mails, paper exception). Corrected on 16.12.2026: Scenario numbers remain as in the plan, the checks of mandatory data, tax and immutability are without own number at BEL-02 or as an addition (Table "Tests").
8. **Rust 1.92** for `ppc-docgen` and thus for `ppc-core` (Type 0.15 needs this); the other Crates remain at 1.88. The CI is building with the current stable version anyway.
9. **Sample data:** real company details of PPC, but an example IBAN (AT61 1904 3002 3457 3201) and invented customers. The real bank account is from the configuration.
10. **Security messages:** Two notifications concerning: `quick-xml` (RUSTSEC-2026-0194/0195) come over Typest → hayagriva → citationberg. References and CSL files do not use the template and no foreign XML files come in Typest, therefore "not affected", review up to 31.3.2027 (`sicherheit/bewertungen.toml`).

## Open

* Mail (M-Con) and Peppol access point.
* Match the document number format with the tax consultation.
* Handing over to the accounting department (Ch. 12, waiting for O-01).
* Documents in further languages (currently German and English, [Languages](sprachen.md)).
