> English machine translation for review · Co-author OpenAI Codex · [German source](../../docs/abnahme.md)

# Decrease in a business process

First version: OpenAI Codex, 16.12.2026 (to 0.8.1). Revised: Claude, 16.12.2026 (0.8.3, 0.8.4), Google Antigravity (Gemini), 16.12.2026 (Plan 1.0.35), according to Wolfgang Preier's specifications of 16.12.2026: **no manual test protocols, an automatic test checks everything itself and reports only deviations.**

References: [ShopPlan 51]](https://github.com/WPreier/ShopPlan/blob/main/docs/51-abnahme.md), [52](https://github.com/WPreier/ShopPlan/blob/main/docs/52-beratung-terminplan.md) (total automatic test), [53](https://github.com/WPreier/ShopPlan/blob/main/docs/53-vertriebsphasen.md) (distribution phases) and [54](https://github.com/WPreier/ShopPlan/blob/main/docs/54-tiefenpruefung-benchmark-ki-plan.md) (Deep exam, solo AI review gate). These are orders for the upcoming PRs. Existing module tests alone do not complete an order.

## Rule for each PR

1. Any new or modified function belongs to scenario IDs from `ShopPlan/tests/szenarien.md`. The ID is in the test (comment or test name), e.g. B. `// Szenario PH-08`.
2. The PR brings the automatic tests for its IDs: success, demolition, unauthorized role, repetition, failure and resumption. If a case is missing in the catalogue, it will be supplemented in the ShopPlan.
3. `node ../ShopPlan/tests/abdeckung.mjs . ../ShopTest --nur-fehlend` shows missing test references. Adjust the second path to the actual checkout. Only the CI report per ID and commit proves the test success.
4. CI runs green. The full total test (ShopTest) runs at night and before each release against staging. Wolfgang only gets a report in red or new gap (ID, Soll, Is, Log, causing commit).
5. **Decision (O-112)** The additional independent model review, the OpenAPI client generation and the shortened preliminary test are available from Chapter 54. Existing risk-based tests and Wolfgang's release remain necessary. Mumo may be used as soon as the app is available in Europe and allowed for the respective use.
6. Only real partner samples with small amounts (T3) and the clearance decision themselves remain human. No automatic production by AI.

## Orders before the first customer order (phase 1)

[Chapter 55](https://github.com/WPreier/ShopPlan/blob/main/docs/55-technik-phase-1.md) and [Chapter 56](https://github.com/WPreier/ShopPlan/blob/main/docs/56-konsistenz.md) add AP-10 before AP-5 and AP-6, AP-8 for DB limits, AP-9 for feed aging, AP-11 to AP-14 for queue, [M-Con]](schnittstellen/m-con.md), Peppol and acquisition as well as AP-15 to AP-18 for webway. H1/H2 before AP-18.

| Block in the repository | What the next PR should automatically prove |
|---|---|
| ppc catalog, ppc compat, ppc warehouse, ppc-cradipa | AP-5 binds revision, source, quantity, country and verification decision per order position. Last piece of two browser profiles at the same time: exactly one reservation. Expired proof blocks the position. |
| ppc task, ticket client AP-4 | RF-30 and RF-33 with missing receipt and later response; no second attempt will be made. KMBHelp also reports back to the finished job. The decision-making ground in the shop. Ticket completion alone does not change any technical decision. When final completion and still open task, create exactly one follow-up ticket per generation with its own shop_ref. |
| ppc-admin, migration 0010 | AP-6 checks each specialized operation at level and object access, even with a foreign role. Access with TLS and metadata verification. Stage 4 before and after 24 hours with test clock and virtual second device. |
| ppc-docgen, migration 0009 | AP-7 equalises payment reference and amount with the order: partial payment, second import of the same extract, correction. PDF, embedded data and BMD test import of the same invoice are machine-compare. Track BEL-03 to BEL-05 (mails) and real Peppol delivery separately. |
| ppc-journal, ppc-verify, WORK | F3 recovery on separate system with locked shipping; old invoice and deletion register are automatically checked, difference list as report. |

## Payments by marketing phase (ShopPlan 53)

No payment code in the repository yet. For modules 12a and 12b: Phase 1 only invoice, without any payment plugin running. Phase 2 Companies with invoice, direct transfer, SEPA direct debit and credit card via `pay-stripe` (ShopPlan 1.0.37, O-108: no mPAY24). Phase 3 Private additionally with direct transfer and SEPA direct debit without online limit as well as card, Klarna and PayPal via a plugin `pay-stripe` up to 1,000 € gross per order. Tests PH-01 to PH-18.

## Contract gap SD-06

The [contract with CRADiPa]](schnittstellen/cradipa.md) only knows `final_report14d` (weak spot) The completion of a serious security incident (one month after notification) is missing. Wolfgang Preier confirmed the CRA reporting readiness on 17.12.2026 as done. O-43, SD-06 and automatic sample P-01 remain independent evidence. Until then, do not send new enum values to the previous service and expand the contract together with CRADiPa versioned.

Co-author: OpenAI Codex

Co-author: OpenAI Codex
