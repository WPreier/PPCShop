> English version · [German source](../../docs/katalog-preis.md)

# Catalogue and prices (version 0.5.0)

Module week 4 according to ShopPlan ch. 17, implemented according to ch. 05 (schemas), ch. 07 (import, pricing, protection rules), ch. 35 (volume prices SV-09), ch. 47 (A-25, A-26, O-94) and ch. 48 §4 (supplier categories, O-99).

Quantities (Wolfgang Preier, 5.12.2026): up to 1000 products with up to 10 images each and one 3D view, up to 10 price updates per day from distributors. The database test `mengengeruest_1000_artikel_10_updates` plays through exactly this: 1000 products, 10 price lists with 1000 rows each, 10,000 published prices, journal chain verified. On the development machine the 10 runs together take about 35 seconds.

## Building blocks

| Crate | Contents |
|---|---|
| `ppc-preis` | pure calculation rules with integers, without a database: `kalkulation` (effective purchase price, cost price, markup, product and group discount, minimum markup, rounding), `kondition` (final price at checkout, volume price from 11 pieces, highest customer discount, promotion, payment method, 30-day lowest price), `schutz` (±5 % against the reference price, price jump, O-94), `quelle` (supplier selection by category, date and price) |
| `ppc-katalog` | `artikel` (products, manufacturers according to GPSR Art. 19, groups), `medien` (images and 3D view), `feed` (price lists), `db` (processes with database and journal), program `ppc-feed` |
| `ppc-core` | new commands `preise-berechnen <lieferant>` and `preisfristen` |

Built on existing code instead of duplicating it: the GTIN check and the manufacturer details as a CCE actor come from `ppc-cradipa`; price approval is recorded through `ppc_db::protokoll::admin_aktion_buchen` (level 3 with IT ticket).

## Amounts

| Quantity | Unit | Example |
|---|---|---|
| Purchasing, pricing (`*_e4`) | Ten-thousandths of a euro | €12.3456 = `123456` |
| Sales prices (`*_cent`) | Cents | €129.90 = `12990` |
| Percentages (`*_bp`) | Basis points | 20 % = `2000` |

No floating point (ch. 40, Clippy `float_arithmetic = deny`). In the journal, amounts are strings.

## Database (migration 0007)

| Schema | Tables |
|---|---|
| `katalog` | `hersteller`, `artikelgruppe` (pricing rule, rounding, VAT), `artikel` (`A-000001`, GTIN, MPN, deviations from the group, customs duty and parcel levy per unit, status `entwurf`/`aktiv`/`ausgelaufen`), `medium` |
| `einkauf` | `lieferant` (category 100/200/300, feed interval, transport per unit, format), `kategorie_artikel` (deviating category per product), `lauf`, `angebot` (staging), `zuordnung` |
| `preis` | `aktuell` (version, gross, net, reference price, orderable), `verlauf`, `vorschlag`, `staffel` |

Limits in the database itself: image position 1 to 10 as part of the primary key, 3D view only at position 1 and only GLB; volume prices only from 11 pieces; at most one open proposal per product. Every price change announces itself with `NOTIFY ppc_preis, '<artikelnummer>:<version>'` so that ppc-core clears the price cache.

Roles: `ppc_feed` (new) may only read suppliers and write the staging tables (`einkauf.lauf`, `einkauf.angebot`) and records its runs in the journal; it does not see catalogue and prices. `ppc_core` maintains catalogue, mappings and prices but does not write to staging. Nobody deletes prices, history, proposals or runs.

New event types, all `nur_information`: `ARTIKEL_ANGELEGT`, `ARTIKEL_GEAENDERT` (media hashes in `doc_sha256`, therefore in the daily seal), `PREISLISTE_EINGELESEN` and `PREISLISTE_VERWORFEN` (file hash in `doc_sha256`), `ZUORDNUNG_BESTAETIGT`, `PREIS_VORGESCHLAGEN`, `PREIS_VERWORFEN`, `BESTELLBARKEIT_GEAENDERT`. `PREIS_VEROEFFENTLICHT` existed already.

## Media

Up to 10 images (AVIF, WebP, JPEG, PNG; at most 10 MiB, each side 200 to 10,000 pixels) and one 3D view (glTF binary 2.0, at most 50 MiB). The format is recognised from the first bytes, not from the file name or MIME type; SVG, GIF, PDF and similar are rejected. An alternative text is mandatory (accessibility). The files are stored by content address as `medien/<sha256>.<endung>`.

## Process A-25: from price list to publication

```text
ppc-feed einlesen <lieferant> <datei>        (role ppc_feed)
  → format from einkauf.lieferant, file hash, plausibility
  → accepted: offers into staging, PREISLISTE_EINGELESEN          exit 0
  → rejected: nothing taken over, old state applies, PREISLISTE_VERWORFEN   exit 3
ppc-core preise-berechnen <lieferant>       (role ppc_core)
  per active product with a confirmed mapping:
  → supplier selection (ch. 48 §4.2) → pricing → protection rule
  → unchanged | published (PREIS_VEROEFFENTLICHT) | proposal (PREIS_VORGESCHLAGEN)
```

**Format of the price list** (`einkauf.lieferant.format`, JSON): separator (default `;`), decimal character (default `,`), character set `utf-8` or `windows-1252`, column names for dealer number, net purchase price and stock (mandatory) and for GTIN, manufacturer number, description, delivery time, surcharges and currency (optional).

```json
{"spalten": {"haendlernummer": "Artikelnr", "ek_netto": "EK", "bestand": "Lager",
             "gtin": "EAN", "mpn": "Herstellernr", "lieferzeit_tage": "Lieferzeit"}}
```

**The whole run is rejected** if: a column is missing, a mandatory field is empty, an amount is unreadable or negative, stock is negative, a dealer number appears twice, the currency is not EUR, the file is not UTF-8, it has more than 200,000 rows or 64 MiB, it has no rows, or fewer than half as many rows as the last accepted run ("Datei deutlich kleiner als üblich", file much smaller than usual). An invalid GTIN does not stop the run; the row is taken over without a GTIN and reported as a note.

**Mapping:** `zuordnungen_vorschlagen` creates unconfirmed mappings where the GTIN or manufacturer number matches exactly one product. Only confirmed ones count (`ZUORDNUNG_BESTAETIGT`).

**Supplier selection:** candidates are suppliers that are not blocked, with a confirmed mapping, stock > 0 or a confirmed delivery time, and a report no older than twice the feed interval (IMP-03). First the best category, within it the lowest effective purchase price (for pricing without a date). If there is no candidate, a published price becomes "derzeit nicht bestellbar" (currently not orderable, block reason `keine_quelle`) and becomes orderable again with the next matching run.

**Pricing:** as in ch. 07, the gross price is always rounded up; rounding per product group: `neun90` (…9.90, default according to the plan), `komma90` (….90) or `cent`. **Decided on 10.12.2026:** accessories and other low-priced products get their own group with `komma90`, so that for example a cable at €3.20 does not cost €9.90. If the price falls below the minimum markup, it is raised to the minimum price.

**Protection rule:** automatic only if the new gross price deviates by at most 5 % from the last manually approved reference price, the minimum markup holds and there is no anomaly (price 0, jump of more than 20 % against the current price, decided by Wolfgang Preier on 10.12.2026). The first price of a product is always a proposal. The same proposal is not created twice; a new one replaces the open one, but the 24 h limit continues to run from the first.

## Process A-26: approval

`vorschlag_freigeben` and `vorschlag_verwerfen` require admin level 3 (passkey or approval session) and record `ADMIN_AKTION` with an IT ticket. An approved price is published and becomes the new reference price. After 24 h without a decision, `ppc-core preisfristen` (hourly by timer, comes with operation) sets products to "vorübergehend nicht bestellbar" (temporarily not orderable) if the old price no longer keeps the minimum markup with the new purchase price (O-94). Rejecting leaves the old price in place; if it does not keep the minimum markup, the product stays blocked until a new run brings a suitable price.

## Checkout

`ppc_preis::kondition::endpreis` calculates volume price → customer (highest discount wins) → promotion → minimum markup → payment method. A surcharge for a payment method is not possible (§ 56 Abs 3 ZaDiG 2018). `preis_lesen` returns the 30-day lowest price for strike-through prices (§ 9a PrAG). Customer conditions and payment method discounts get their tables with the customer module.

## Deviations and interpretations

* **IMP-02** ("run stopped, proposal, old price applies"): a price jump does not stop the whole run but leads to a proposal for the product concerned; the other products continue normally. A run is stopped entirely for errors in the file (ch. 07 "Plausibility", A-25 FE).
* **Jump threshold** 20 % against the current price, upwards and downwards; above it always manual approval (Wolfgang Preier, 10.12.2026; it was 30 % in 0.5.0). Because a proposal is created from 5 % against the reference price anyway, the jump is mainly a separate reason in the admin app ("Preissprung") and also applies when the reference price is still close.
* **PRE-01** ("three price steps of +4 % each, third step above 5 %"): the second step is already above 5 % against the reference price, at +8.16 %. The test checks the rule as described in ch. 07.
* **Feed interval** in minutes (`intervall_min`, 5 to 10,080).
* Customs duty and parcel levy are stored per product, transport per supplier.

## Open in module week 4

* Fetching the price lists over HTTPS, SFTP and REST with a systemd timer per supplier and an archive of raw files; this needs the access data and formats of the distributors (V-10). Today `ppc-feed` reads a file.
* Further formats: XML, JSON, EDIFACT PRICAT; the "second feed" from the plan comes with the real format of the second distributor and the virtual distributor in ShopTest.
* Compatibility attributes (KOM-01), warehouses and storage locations (SV-16), stock rule per product: implemented in 0.6.0 ([lager-kompat.md](lager-kompat.md)). Open: delivery time history, additional services per group (SV-17).
* Fields for mandatory information (warnings, energy label, battery etc.) come with the manufacturer file (H1) and go to CRADiPa through `ppc-cradipa`.
* An open item with an IT ticket for every proposal (page "Offene Punkte", ch. 48) comes with the task module; until then the proposal is in `preis.vorschlag` and in the journal.
* VAT per country of destination (OSS) for private customers in the EU.
