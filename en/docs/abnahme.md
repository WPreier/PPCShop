> English version · [German source](../../docs/abnahme.md)

# Acceptance of a business process

First version: OpenAI Codex, 16.12.2026 (for 0.8.1). Revised: Claude, 16.12.2026 (0.8.3, 0.8.4), Google Antigravity (Gemini), 16.12.2026 (plan 1.0.35), according to the instructions of Wolfgang Preier of 16.12.2026: **no manual test records; an automatic test checks everything itself and reports only deviations.**

Reference: [ShopPlan 51](https://github.com/WPreier/ShopPlan/blob/main/docs/51-abnahme.md), [52](https://github.com/WPreier/ShopPlan/blob/main/docs/52-beratung-terminplan.md) (automatic overall test), [53](https://github.com/WPreier/ShopPlan/blob/main/docs/53-vertriebsphasen.md) (sales phases) and [54](https://github.com/WPreier/ShopPlan/blob/main/docs/54-tiefenpruefung-benchmark-ki-plan.md) (in-depth review, solo AI review gate). These are tasks for the coming PRs. Existing module tests alone do not complete a task.

## Rule for every PR

1. Every new or changed function belongs to scenario IDs from `ShopPlan/tests/szenarien.md`. The ID is in the test (comment or test name), e.g. `// Szenario PH-08`.
2. The PR brings the automatic tests for its IDs: success, cancellation, unauthorised role, repetition, failure and resumption. If a case is missing from the catalogue, it is first added in ShopPlan.
3. `node ../ShopPlan/tests/abdeckung.mjs . ../ShopTest --nur-fehlend` shows missing test references. Adjust the second path to the actual checkout. Only the CI report per ID and commit proves that the test succeeded.
4. The CI is green. The full overall test (ShopTest) runs at night and before every release against staging. Wolfgang gets a report only if it is red or there is a new gap (ID, expected, actual, log, commit that caused it).
5. **For decision (O-112):** the additional independent model review, the generation of OpenAPI clients and the shortened preliminary test from chapter 54. Existing risk-based tests and Wolfgang's approval remain necessary. Mumo may be used as soon as the app is available in Europe and permitted for the use in question.
6. Only real partner tests with small amounts (T3) and the release decision itself remain with people. No automatic release to production by AI.

## Tasks before the first customer order (phase 1)

[Chapter 55](https://github.com/WPreier/ShopPlan/blob/main/docs/55-technik-phase-1.md) and [chapter 56](https://github.com/WPreier/ShopPlan/blob/main/docs/56-konsistenz.md) add AP-10 before AP-5 and AP-6, AP-8 for DB limits, AP-9 for ageing feeds, AP-11 to AP-14 for queue, [M-Con](schnittstellen/m-con.md), Peppol and takeover, and AP-15 to AP-18 for the web path. Complete H1/H2 before AP-18.

| Building block in the repository | What the next PR must prove automatically |
|---|---|
| ppc-katalog, ppc-kompat, ppc-lager, ppc-cradipa | For each order item, AP-5 binds revision, source, quantity, country and check decision. Last piece from two browser profiles at the same time: exactly one reservation. Expired evidence blocks the item. |
| ppc-aufgabe, ticket client AP-4 | RF-30 and RF-33 with a missing receipt and a late answer; another attempt creates no second ticket. KMBHelp first reports back as done even after hinfaellig (obsolete). The reason for the decision is kept in the shop. Closing the ticket alone changes no business decision. On final closure with the task still open, create exactly one follow-up ticket per generation with its own shop_ref. |
| ppc-admin, migration 0010 | AP-6 checks every business operation for level and object access, also with a foreign role. Access with TLS and metadata check. Level 4 before and after 24 hours with a test clock and a virtual second device. |
| ppc-docgen, migration 0009 | AP-7 matches payment reference and amount with the order: partial payment, second import of the same statement, correction. PDF, embedded data and BMD test import of the same invoice are compared by machine. Track BEL-03 to BEL-05 (mails) and real Peppol delivery separately. |
| ppc-journal, ppc-verify, WORM | F3 rebuild on a separate system with sending blocked; an old invoice and the deletion register are re-checked automatically, list of differences as a report. |

## Payments by sales phase (ShopPlan 53)

There is no payment code in the repository yet. For modules 12a and 12b: phase 1 invoice only, able to run without any payment plugin. Phase 2 companies with invoice, direct bank transfer, SEPA direct debit and credit card through `pay-stripe` (ShopPlan 1.0.37, O-108: no mPAY24). Phase 3 private customers additionally with direct bank transfer and SEPA direct debit without an online limit, and card, Klarna and PayPal through one plugin `pay-stripe` up to €1,000 gross per order. Tests PH-01 to PH-18.

## Contract gap SD-06

The [contract with CRADiPa](schnittstellen/cradipa.md) knows only `final_report14d` (vulnerability). The final report for a severe security incident (one month after notification) is missing. Wolfgang Preier confirmed on 17.12.2026 that readiness for CRA reporting is done. O-43, SD-06 and the automatic test P-01 remain separate evidence. Until then, send no new enum values to the existing service, and extend the contract together with CRADiPa in a new version.

Co-author: OpenAI Codex
