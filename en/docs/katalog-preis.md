> English machine translation for review · Co-author OpenAI Codex · [German source](../../docs/katalog-preis.md)

# Catalogue and prices (version 0.5.0)

Module week 4 according to ShopPlan, chap. 17, implemented according to chap. 05 (Schemas), chap. 07 (Import, calculation, protection rules), chap. 35 (Square prices SV-09), chap. 47 (A-25, A-26, O-94) and chap. 48 §4 (supplier categories, o-99).

Volume scaffold (Wolfgang Preier, 5.12.2026): up to 1000 articles with up to 10 images each and a 3D view, up to 10 price updates per day from distributors. The database test `mengengeruest_1000_artikel_10_updates` plays through exactly that: 1000 articles, 10 price lists with 1000 lines each, 10,000 published prices, journal chain checked. The 10 runs on the development computer take about 35 seconds.

## Blocks

| Crate | Contents |
|---|---|
| `ppc-preis` | pure calculation rules, integer, without database: `kalkulation` (effective EC, production price, surcharge, product and group discount, minimum surcharge, rounding), `kondition` (Final price at the cash desk, season from 11 pieces, highest customer discount, promotion, payment method, 30-day low price), `schutz` (±5 % against the reference price, price jump, O-94), `quelle` (supplier choice by category, date and price) |
| `ppc-katalog` | `artikel` (Articles, manufacturer according to GPSR Art. 19, groups), `medien` (images and 3D view), `feed` (Price lists), `db` (flows with database and journal), program `ppc-feed` |
| `ppc-core` | new commands `preise-berechnen <lieferant>` and `preisfristen` |

Built on existing code instead of double: GTIN test and manufacturer's specifications as CCE-shareholder come from `ppc-cradipa`; the price release booked over `ppc_db::protokoll::admin_aktion_buchen` (Level 3 with IT ticket).

## Amount

| Size | Unit | Example |
|---|---|---|
| Purchase, calculation (`*_e4`) | Ten thousandths of euro | 12,3456 € = `123456` |
| Sales prices (`*_cent`) | Cent | 129,90 € = `12990` |
| Percentages (`*_bp`) | Base points | 20 % = `2000` |

No floating point (Ch. 40, Clippy) `float_arithmetic = deny`). The journal has amounts as strings.

## Database (migration 0007)

| Scheme | Tables |
|---|---|
| `katalog` | `hersteller`, `artikelgruppe` (Calculation rule, rounding, VAT), `artikel` (`A-000001`, GTIN, MPN, deviations from group, customs and parcel tax per unit, status `entwurf`/`aktiv`/`ausgelaufen`), `medium` |
| `einkauf` | `lieferant` (category 100/200/300, feed interval, transport per unit, format), `kategorie_artikel` (deviating category per article), `lauf`, `angebot` (Staging), `zuordnung` |
| `preis` | `aktuell` (version, gross, net, reference price, orderable), `verlauf`, `vorschlag`, `staffel` |

Limits in the database itself: Image position 1 to 10 as part of the primary key, 3D view only position 1 and only GLB; season only from 11 pieces; per article only one open proposal. Each price change is reported by `NOTIFY ppc_preis, '<artikelnummer>:<version>'`So that ppc-core will empty the price cache.

Rolls: `ppc_feed` (new) only suppliers may read and write the staging (`einkauf.lauf`, `einkauf.angebot`) and book his runs in the journal; catalog and prices do not see it. `ppc_core` maintains catalog, assignments and prices, but does not write any staging. No one will cancel prices, course, proposals and runs.

New event types, all `nur_information`: `ARTIKEL_ANGELEGT`, `ARTIKEL_GEAENDERT` (Media hashes in `doc_sha256`", so that in the day seal), `PREISLISTE_EINGELESEN` and `PREISLISTE_VERWORFEN` (File hash in `doc_sha256`), `ZUORDNUNG_BESTAETIGT`, `PREIS_VORGESCHLAGEN`, `PREIS_VERWORFEN`, `BESTELLBARKEIT_GEAENDERT`. `PREIS_VEROEFFENTLICHT` There was already.

## Media

Up to 10 images (AVIF, WebP, JPEG, PNG; maximum 10 MiB, each edge 200 to 10 000 pixels) and a 3D view (glTF-Binär 2.0, maximum 50 MiB). The format is detected from the first bytes, not from file name or MIME specification; SVG, GIF, PDF and similar are rejected. An alternative text is mandatory (accessibility). The files are addressed as `medien/<sha256>.<endung>`.

## Expiry date A-25: Price list until publication

```text
ppc-feed einlesen <lieferant> <datei>        (Rolle ppc_feed)
  → Format aus einkauf.lieferant, Datei-Hash, Plausibilität
  → übernommen: Angebote ins Staging, PREISLISTE_EINGELESEN       Exit 0
  → verworfen:  nichts übernommen, alter Stand gilt, PREISLISTE_VERWORFEN   Exit 3
ppc-core preise-berechnen <lieferant>       (Rolle ppc_core)
  je aktivem Artikel mit bestätigter Zuordnung:
  → Lieferantenwahl (Kap. 48 §4.2) → Kalkulation → Schutzregel
  → unverändert | veröffentlicht (PREIS_VEROEFFENTLICHT) | Vorschlag (PREIS_VORGESCHLAGEN)
```

**Pricelist format** (`einkauf.lieferant.format`, JSON: Delimitation (default) `;`), decimal characters (default) `,`), character set `utf-8` or `windows-1252`, column names for dealer number, EC net and inventory (mandatory) as well as GTIN, manufacturer number, name, delivery time, surcharges and currency (optional).

```json
{"spalten": {"haendlernummer": "Artikelnr", "ek_netto": "EK", "bestand": "Lager",
             "gtin": "EAN", "mpn": "Herstellernr", "lieferzeit_tage": "Lieferzeit"}}
```

**Whole course discarded**, if: column missing, mandatory field blank, amount unreadable or negative, negative stock, dealer number double, currency not EUR, no UTF-8, more than 200 000 lines or 64 MiB, no line, or less than half as many lines as in the last run taken over ("file significantly smaller than usual"). An invalid GTIN does not stop the run; the line is taken without GTIN and reported as a hint.

**Allocation:** `zuordnungen_vorschlagen` creates unconfirmed assignments where GTIN or manufacturer number fits exactly one item. Counting do only confirmed (`ZUORDNUNG_BESTAETIGT`).

**Supplier choice:** Candidates are non-locked suppliers with confirmed assignment, inventory > 0 or confirmed delivery time and a message no older than the double feed interval (IMP-03). First, the best category, in it the lowest effective EC (for calculation without appointment). If there is no candidate, a published prize "currently not available" (several `keine_quelle`) and with the next matching run.

**Calculation:** as in Chapter 07, gross price always rounded; rounding per article group: `neun90` (...9,90, standard according to plan), `komma90` (...,90) or `cent`. **Decides 10.12.2026:** Accessories and other cheap items get their own group with `komma90`==References== A cable of € 3.20 is not charged 9.90. If the minimum premium is below, the minimum price shall be increased.

**Protection rule:** automatically only if the new gross price differs from the last manual reference price at a maximum of 5 %, the minimum surcharge is kept and there is no anomaly (price 0, jump over 20 % against the current price, decided by Wolfgang Preier on 10.12.2026). The first price of an article is always a proposal. The same proposal is not made twice; a new one replaces the open one, but the 24-hour deadline continues from the first.

## Expiry A-26: Release

`vorschlag_freigeben` and `vorschlag_verwerfen` request admin level 3 (passkey or clearance session) and book `ADMIN_AKTION` with IT ticket. A released price will be published and the new reference price. `ppc-core preisfristen` (by time, comes with the farm) after 24 hours without decision sets on "temporarily not order" if the old price with the new purchase price no longer holds the minimum surcharge (O-94). Discarding leaves the old price standing; if it does not keep the minimum surcharge, the article will remain blocked until a new run brings a suitable price.

## Cash

`ppc_preis::kondition::endpreis` calculates season → customer (highest discount wins) → action → minimum surcharge → payment method. A payment method surcharge is not possible (§ 56 para. 3 ZaDiG 2018). `preis_lesen` provides the 30-day low price for strike prices (§ 9a PrAG). Customer conditions and payment type discounts get their tables with the customer module.

## Deviations and interpretations

* **IMP-02** (Run stopped, proposal, old price applies): a price jump does not last the whole run, but leads to a proposal for the article concerned; the remaining articles continue normally. A run is stopped when errors are detected in the file (Ch. 07 "Plausibility", A-25 FE).
* **Jump threshold** 20% against the current price, up and down; manual release over and above it (Wolfgang Preier, 10.12.2026; in 0.5.0 it was 30%). Because a proposal is already made from 5% against the reference price, the jump is primarily a separate reason in the admin app ("price jump") and applies even if the reference price is still close.
* **PRE-01** (three steps in +4%, third step in over 5%): the second step is already over 5% against the reference price, with +8.16 %. The test checks the rule as described in chapter 07.
* **Feed interval** as minutes (`intervall_min`, 5 to 10 080).
* Customs and parcel tax are per item, transport per supplier.

## Open in module week 4

* Retrieve price lists via HTTPS, SFTP and REST with systemd-Timer per supplier and raw file archive; this requires the accesses and formats of the distributors (V-10). Today Reads `ppc-feed` a file.
* Other formats: XML, JSON, EDIFACT PRICAT; the "second feed" from the plan comes with the real format of the second distributor and the virtual distributor in ShopTest.
* Compatibility features (COM-01), storage and storage locations (SV-16), storage rules per item: converted into 0.6.0 ([lager-kompat.md)](lager-kompat.md)). Open: Delivery time history, additional services per group (SV-17).
* Mandatory fields (warnings, energy label, battery, etc.) come with the manufacturer's file (H1) and pass over `ppc-cradipa` an CRADiPa.
* Open point with IT ticket for each proposal (page "Open points", chap. 48) comes with the task module; until then the proposal is in `preis.vorschlag` and in the journal.
* VAT per country of destination (OSS) for EU private customers.
