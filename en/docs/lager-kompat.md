> English version · [German source](../../docs/lager-kompat.md)

# Warehouses, compatibility and open items (version 0.6.0)

Module week 4, second part, according to ShopPlan ch. 17. Implemented according to:

* Ch. 05: schemas `katalog`, `lager` and `aufgabe`.
* Ch. 07: compatibility check.
* Ch. 38: several warehouses.
* Ch. 47 G-04: every reservation has an expiry date.
* Ch. 48 §2: page "Offene Punkte" (open items).
* Ch. 48 §3: stock rule per product, availability K-07, reorder proposal.

Assignment: Wolfgang Preier, 10.12.2026, 23:38: "mach im Plan weiter" (continue with the plan).

## Building blocks

| Crate | Contents |
|---|---|
| `ppc-kompat` | Attribute templates per category (SV-11) and rule engine, without a database |
| `ppc-aufgabe` | Catalogue of the types of open items (ch. 48 §2.4) and their processes: report, take over, postpone, complete, enter ticket |
| `ppc-lager` | Stock rule, availability K-07, reorder quantity (pure) and the processes with a database (`db`) |
| `ppc-katalog` | new: `kompat` (set attributes, check cart, matching products), type of product, publication only with a stock rule, open item "Preisfreigabe" (price approval) |
| `ppc-core` | new commands `reservierungen-ablaufen`, `offene-punkte` and `aufgabentypen`; `preise-berechnen` then refreshes the reorder proposals |

## Compatibility check

Attributes are stored per product as `jsonb` in `katalog.artikel.merkmale`, with a GIN index for filters. Before saving they are checked against the template of the category. Unknown attributes, wrong types and values that are not permitted are rejected.

There are 14 categories: CPU, mainboard, memory, case, power supply, graphics card, SSD, hard disk, notebook, PC, monitor, docking station, peripherals and software.

| Rule | Parts | "Does not fit" if |
|---|---|---|
| `sockel` | CPU, mainboard | the sockets differ |
| `speichertyp` | Memory, mainboard/computer | the type is not supported (KOM-01) |
| `speicherbauform` | Memory, mainboard/computer | DIMM and SO-DIMM are mixed |
| `speichertakt` | Memory, mainboard/computer | never: a clock rate that is too high only gives the note "runs at no more than …" |
| `speicherslots`, `speicher_max` | all modules, mainboard/computer | there are more modules than slots or more GB than permitted |
| `formfaktor` | Mainboard, case | the case does not take the form factor |
| `gpu_laenge` | Graphics card, case | the card is longer than the space |
| `netzteil` | CPU and graphics cards, power supply | the output is below demand + 75 W base load. Below a +20 % reserve: "fits" with the note "just enough" |
| `laufwerke` | SSD/hard disk, case/mainboard | there are more 2.5″/3.5″/M.2 drives than bays |
| `anschluss` | Peripherals/docking station/monitor, computer/graphics card/docking station | there is no matching port. Thunderbolt also counts as USB-C, a newer Thunderbolt version also as an older one |
| `betriebssystem` | Software/peripherals/docking station, computer | the operating system is not supported |

How the result is formed:

* Each rule returns "fits", "does not fit" or "unknown" with a reason.
* If an attribute is missing, the result is "unknown", never "fits".
* The overall result is the worst finding.
* Without a connecting rule there is no finding. A mouse next to a toner cartridge gives no warning.

Use:

* Cart and package editor show only "does not fit" as a warning (`Bericht::warnungen`).
* The product page and the accessory suggestion (KOM-02) offer only products that **certainly** fit (`passt_sicher`, that is at least one rule and everything "fits").

**Interpretations:**

* The rules are in the code and not in the database (rule set `kompat-1`). This way they are tested, versioned and signed in the release. Ch. 05 names compatibility rules in the schema `katalog`; the attributes are stored there.
* A base load of 75 W and a reserve of 20 % for the power supply are assumptions. Please confirm or change them.

## Warehouses (migration 0008)

| Table | Contents |
|---|---|
| `lager.lager` | own warehouses; `pilgersdorf` has been created (SV-16). `verkauf = false` for a pure spare parts depot (ch. 38) |
| `lager.lagerort` | Storage locations per warehouse |
| `lager.bestand` | Quantity per product and storage location; never negative, never deleted |
| `lager.reservierung` | Reservations with expiry (G-04) and fixed allocations without expiry |
| `lager.umlagerung` | Transfer between warehouses: not for sale while in transit (LAG-01) |
| `lager.artikel_lagerregel` | "Mindestlager" (minimum stock ≥ 1, target stock, packaging unit) or "extern genügt" (external stock is enough) |
| `einkauf.bestellung` | Supplier orders from the reorder proposal (status "angelegt"; sending follows with A-13) |

A distributor is **not a warehouse**. Its reports in `einkauf.angebot` count only as "available externally".

How free stock is calculated:

* **Free stock** = stock − active reservations − fixed allocations, across all sales warehouses.
* A stock correction below the reservations is allowed, because the count is what applies. Free stock then stays at 0.
* Every change to the stock of a product runs under a transaction lock. Two reservations therefore never get the same piece.

Processes and events:

| Process | Function | Event |
|---|---|---|
| Set stock rule (admin level 2) | `lagerregel_setzen` | ADMIN_AKTION + LAGERREGEL_GEAENDERT |
| Goods receipt, also for an order | `wareneingang` | WARENEINGANG |
| Stock correction with reason (level 2) | `bestand_korrigieren` | ADMIN_AKTION + BESTAND_KORRIGIERT |
| Transfer within / between warehouses | `umlagern`, `umlagerung_eingang` | UMLAGERUNG / UMLAGERUNG_START, UMLAGERUNG_EINGANG |
| Reserve (order button) | `reservieren` | RESERVIERUNG_ANGELEGT |
| Order accepted | `reservierung_fest` | RESERVIERUNG_FEST |
| Withdrawal, cancellation | `reservierung_freigeben` | RESERVIERUNG_FREIGEGEBEN |
| Expiry run (every minute) | `reservierungen_ablaufen` | RESERVIERUNG_FREIGEGEBEN |
| Confirm reorder (level 2) | `nachbestellung_bestaetigen` | ADMIN_AKTION + LIEFERANTENBESTELLUNG_ANGELEGT + AUFGABE_ABGESCHLOSSEN |

If free stock is not enough for a reservation, `reservieren` reports the rest as "to be procured". With several sales warehouses it first reserves in the one with the most free stock. Choosing the warehouse by distance to the customer comes in week 20 (ch. 38).

Goods can be **published** only when every active sales warehouse has a stock rule. Services, subscriptions and packages do not need one (`katalog.artikel.art`).

### Availability (K-07)

| Situation | Display |
|---|---|
| own free stock > 0 | "Auf Lager (n Stück)" (in stock), above 10 "Auf Lager (mehr als 10)" |
| own stock 0, a permitted supplier with stock > 0 and a current report | "Lieferbar in x bis y Tagen" (available in x to y days) |
| otherwise | "Derzeit nicht bestellbar" (currently not orderable, RF-29) |
| blocked (e.g. O-94) | "Vorübergehend nicht bestellbar" (temporarily not orderable) |
| not active or without a price | not for sale |

Which supplier counts:

* "Current" means no older than twice the feed interval (IMP-03) and at most 48 h (A-25).
* Among several suppliers, the order of the supplier selection applies, that is category before delivery time.
* "keine_quelle" is not a block. With own stock the product stays orderable.

**Interpretation:** the range y = x + 2 days applies until the delivery forecast is available (ch. 07, week 9).

### Minimum stock and reorder proposal

After every change, `mindestlager_pruefen` checks the rule per warehouse:

* If free stock is below the minimum, the open item "Mindestlager unterschritten" (below minimum stock) is created. With free stock 0 it is "urgent".
* The item contains the proposal: quantity = target − free − on order, rounded up to the packaging unit. The supplier comes from the supplier selection.
* Once the situation is resolved, the item becomes "hinfällig" (obsolete).

What the admin can do:

* confirm, also with a different quantity or supplier,
* change the minimum stock,
* postpone the item until a date.

There is no automatic reordering (O-101).

**Interpretation:** the item is created only if free + on order is also below the minimum. Otherwise every reservation would reopen an item that has already been ordered.

## Open items (ch. 48 §2)

* Types are an enumeration in the code. `ppc-core aufgabentypen` prints the table for plan and help.
* Number `OP-<Jahr>-<laufend>` (year, running number). There is at most one open item per type and reference (unique index). A new report of the same situation updates the item.
* Status: open, in progress, postponed, done, obsolete. Journal: AUFGABE_ANGELEGT and AUFGABE_ABGESCHLOSSEN (with duration and IT ticket ID).
* Ticket system: the column `ticket_status` is the queue (`ausstehend` → `angelegt` → `schliessen`). The IT ticket ID of the item is recorded with every admin action on it. The client for the IT ticket system comes with the admin API.
* Connected so far:
  * "Preisfreigabe" (price approval, A-26): created with the proposal, done through approval or rejection, obsolete if the price falls back within the protection rule; "urgent" after the time limit has passed.
  * "Mindestlager unterschritten" (below minimum stock).

## Tests

* `ppc-kompat`: 9 unit tests, including KOM-01, slots, sockets, unknown, power supply, drives, ports, operating system, template.
* `ppc-lager`: 4 unit tests, including the K-07 table, RF-29, the 48 h limit, category before delivery time and the reorder proposal.
* `ppc-aufgabe`: 1 unit test for the catalogue.
* Database tests in `ppc-lager/tests/lager_db.rs`:
  * K-07 with reservation, expiry run, minimum stock, postponing, IT ticket, reorder and goods receipt for the order,
  * LAG-01 transfer, stock correction and permissions,
  * service without a stock rule.
* Database test in `ppc-katalog`: KOM-01/KOM-02 with the database. The price approval test also checks the open items.

## Still open

* Stocktaking per warehouse with a counting list and INVENTUR_DIFFERENZ (LAG-03), write-down (LAG-04), stock value per location (LAG-05): week 20.
* Choosing the warehouse by distance to the customer (LAG-02): week 20.
* Serial numbers at goods receipt, and picking: come with shipping and orders.
* Client for the IT ticket system (`POST /tickets`, `PATCH /tickets/{id}`): with the admin API.
* Packages inherit the availability of their parts: with the packages (week 8).
* AI suggestions on compatibility: later, marked as "KI-Vorschlag" (AI suggestion); the rule engine decides.
