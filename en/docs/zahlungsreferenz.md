> English machine translation for review · Co-author OpenAI Codex · [German source](../../docs/zahlungsreferenz.md)

# Document numbers and payment reference

Default: Wolfgang Preier, 9.12.2026. Implementation: `crates/ppc-beleg` (Rust), migration 0004 (`beleg.zahlungsreferenz`, `beleg.aus_zahlungsreferenz`). For customers explained: [FAQ F-ZA-01](../oeffentlich/faq/zahlung-referenz.md).

## Document number

Format `<Kreis>-<Jahr>-<laufende Nummer>`The number is always 6-digit: `RE-2027-000001`.

| Circle | Evidence |
|---|---|
| AN | Offer |
| AU | Mission |
| RE | Invoice |
| GU | Credit |
| LS | Delivery note |
| MA | Warning |

The number runs from 000001 to 999999 per circle and calendar year. It is given in the database transaction of the document: If the document is not stored, the number will not be used. For more than 999999 documents in a circle and year, the database refuses to perform instead. The circles and format must be finally coordinated with the tax advisory services (O-40).

## Payment reference

For the purpose of the transfer, card payment and SEPA direct debit, the same number shall be used: **from digits only** formed: Many banking apps, card statements and cashier systems lose letters and hyphens or change them, digits remain.

### Education

| Step | Rule | Example `RE-2027-000001` |
|---|---|---|
| 1 | Replace each circle letter with its decimal ASCII code (A = 65 ... Z = 90, always two digits) | R = 82, E = 69 → `8269` |
| 2 | Add year (4 digits) and number (6 digits) | `82692027000001` (14 points) |
| 3 | `00` hang and form the rest at Division by 97 | `8269202700000100 mod 97 = 5` |
| 4 | Test number = 98 – Rest, always double digits (02 to 98) | `98 − 5 = 93` |
| 5 | Test number **before** the 14 digits | `9382692027000001` (16 points) |

For typing, the reference is shown in groups of four: `9382 6920 2700 0001`.

### Test

Put the first two digits to the end and divide by 97. The rest must be: **1** be:
`8269202700000193 mod 97 = 1` → valid.

The document number is then recovered: digits 3–4 and 5–6 are the ASCII codes of the circle letters (65 to 90), 7–10 the year, 11–16 the number.

### Why MOD 97

It is the same procedure as with IBAN (ISO 7064, MOD 97-10, ISO 13616) and with the international creditor reference RF (ISO 11649). It's certain to recognize:

* every single false digit,
* each turner of two adjacent digits,

and most other errors (the probability that a random error will remain unrecognized is about 1 to 97). The test `jeder_einzelfehler_und_jeder_dreher_faellt_auf` in `ppc-beleg` checks the first two properties for all the bodies.

### Where the reference stands

| Numbered | Field |
|---|---|
| Transfer, EPC QR code (code) on account and cash | Use (unstructured, up to 140 characters). The structured field of the EPC QR code only accepts RF references according to ISO 11649, so it is left blank. |
| SEPA direct debit (pain.008) | Purpose (`RmtInf/Ustrd`) and end-to-end reference (`EndToEndId`(up to 35 characters) |
| Card payment | ==References====External links==* Official website B. `PPC 9382692027000001` (for Stripe no more than 22 characters); also in the metadata of payment |

### Comparison of receipts

`ppc-bank` searches in camt.053/054 the reference in `EndToEndId`, in structured and unstructured uses: 16 digits per piece or in groups of four (`Belegnummer::im_text_finden`). Only references with valid check digit count. If the check digit is not correct (client's tip error), nothing is automatically assigned; the receipt is sent as a suggestion (amount and name) to the admin (ShopPlan, chap. 08).

### Counterprobe

```sql
SELECT beleg.zahlungsreferenz('RE-2027-000001');        -- 9382692027000001
SELECT beleg.aus_zahlungsreferenz('9382 6920 2700 0001'); -- RE-2027-000001
SELECT beleg.aus_zahlungsreferenz('9382692027000002');    -- NULL (Prüfziffer falsch)
```

The test `zahlungsreferenz_sql_gleich_rust` verify that the database and `ppc-beleg` The same result.
