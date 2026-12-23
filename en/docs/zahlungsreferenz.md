> English version · [German source](../../docs/zahlungsreferenz.md)

# Document numbers and payment reference

Specified by Wolfgang Preier, 9.12.2026. Implementation: `crates/ppc-beleg` (Rust), migration 0004 (`beleg.zahlungsreferenz`, `beleg.aus_zahlungsreferenz`). Explained for customers: [FAQ F-ZA-01](../oeffentlich/faq/zahlung-referenz.md).

## Document number

Format `<Kreis>-<Jahr>-<laufende Nummer>` (series, year, running number), the number always with 6 digits: `RE-2027-000001`.

| Series | Document |
|---|---|
| AN | Quotation |
| AU | Order |
| RE | Invoice |
| GU | Credit note |
| LS | Delivery note |
| MA | Reminder |

The number runs without gaps from 000001 to 999999 per series and calendar year. It is assigned in the database transaction of the document: if the document is not saved, the number is not used up. With more than 999999 documents in one series and year, the database refuses instead of truncating. Series and format still have to be finally agreed with the tax adviser.

## Payment reference

For the remittance information of bank transfers, card payments and SEPA direct debits, the same number is formed **from digits only**: many banking apps, card statements and point-of-sale systems lose or change letters and hyphens, digits are preserved.

### How it is formed

| Step | Rule | Example `RE-2027-000001` |
|---|---|---|
| 1 | Replace each letter of the series by its decimal ASCII code (A = 65 … Z = 90, always two digits) | R = 82, E = 69 → `8269` |
| 2 | Append the year (4 digits) and the number (6 digits) | `82692027000001` (14 digits) |
| 3 | Append `00` and take the remainder of the division by 97 | `8269202700000100 mod 97 = 5` |
| 4 | Check number = 98 − remainder, always two digits (02 to 98) | `98 − 5 = 93` |
| 5 | Put the check number **in front of** the 14 digits | `9382692027000001` (16 digits) |

For typing, the reference is shown in groups of four: `9382 6920 2700 0001`.

### Verification

Move the first two digits to the end and divide by 97. The remainder must be **1**:
`8269202700000193 mod 97 = 1` → valid.

Then the document number is recovered: digits 3–4 and 5–6 are the ASCII codes of the series letters (65 to 90), 7–10 the year, 11–16 the number.

### Why MOD 97

It is the same method as for the IBAN (ISO 7064, MOD 97-10, ISO 13616) and for the international creditor reference RF (ISO 11649). It reliably detects:

* every single wrong digit,
* every swap of two neighbouring digits,

and most other errors (the probability that a random error goes unnoticed is about 1 in 97). The test `jeder_einzelfehler_und_jeder_dreher_faellt_auf` in `ppc-beleg` checks the first two properties for all positions.

### Where the reference appears

| Payment method | Field |
|---|---|
| Bank transfer, EPC QR code ("Zahlen mit Code") on the invoice and at the checkout | Remittance information (unstructured, up to 140 characters). The structured field of the EPC QR code accepts only RF references according to ISO 11649, so it is left empty. |
| SEPA direct debit (pain.008) | Remittance information (`RmtInf/Ustrd`) and end-to-end reference (`EndToEndId`, up to 35 characters) |
| Card payment | Addition to the provider's statement descriptor, e.g. `PPC 9382692027000001` (at most 22 characters with Stripe); also in the metadata of the payment |

### Matching incoming payments

`ppc-bank` looks for the reference in camt.053/054, in `EndToEndId` and in the structured and unstructured remittance information: 16 digits in one piece or in groups of four (`Belegnummer::im_text_finden`). Only references with a valid check number count. If the check number is wrong (typing error by the customer), nothing is matched automatically; the payment goes to the admin as a suggestion based on amount and name (ShopPlan ch. 08).

### Cross-check

```sql
SELECT beleg.zahlungsreferenz('RE-2027-000001');        -- 9382692027000001
SELECT beleg.aus_zahlungsreferenz('9382 6920 2700 0001'); -- RE-2027-000001
SELECT beleg.aus_zahlungsreferenz('9382692027000002');    -- NULL (Prüfziffer falsch)
```

The test `zahlungsreferenz_sql_gleich_rust` checks that the database and `ppc-beleg` return the same result.

<!-- Co-author: OpenAI Codex -->
