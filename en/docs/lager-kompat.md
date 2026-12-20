> English machine translation for review · Co-author OpenAI Codex · [German source](../../docs/lager-kompat.md)

# Carrier, compatibility and open points (version 0.6.0)

Module week 4, second part, according to ShopPlan chap. 17. Moved to:

* Chapter 05: Schemes `katalog`, `lager` and `aufgabe`.
* Chapter 07. Compatibility check.
* Cape 38: several lagers.
* Chapter 47 G-04: each reservation has an expiration date.
* Chapter 48 §2: "Open Points" page.
* Chapter 48 §3: Stock rule per item, Availability K-07, reorder proposal.

Commission: Wolfgang Preier, 10.12.2026, 23:38: "Continue in the plan.

## Blocks

| Crate | Contents |
|---|---|
| `ppc-kompat` | Feature templates per category (SV-11) and rule engine, without database |
| `ppc-aufgabe` | Catalogue of types of open points (Ch. 48 §2.4) and the procedures for this: report, take over, reset, complete, enter ticket |
| `ppc-lager` | Stock rules, availability K-07, reorder quantity (pure) and the processes with database (`db`) |
| `ppc-katalog` | new `kompat` (Set features, check cart, matching articles), type of article, publication only with stock rule, open point "Price release" |
| `ppc-core` | new commands `reservierungen-ablaufen`, `offene-punkte` and `aufgabentypen`; `preise-berechnen` then refreshes the reorder proposals |

## Compatibility check

Characteristics are given as `jsonb` in `katalog.artikel.merkmale`, with GIN index for filters. You will be checked against the presentation of the category before saving. Unknown characteristics, false types and illicit values are rejected.

There are 14 categories: CPU, motherboard, memory, housing, power supply, graphics card, SSD, hard disk, notebook, PC, monitor, docking station, peripherals and software.

| Rule | Parts | ‘Does not fit' if: |
|---|---|---|
| `sockel` | CPU, motherboard | the sockets are different |
| `speichertyp` | Memory, motherboard/computer | the type is not supported (COM-01) |
| `speicherbauform` | Memory, motherboard/computer | Mix DIMM and SO-DIMM |
| `speichertakt` | Memory, motherboard/computer | never: Too high a clock only gives the hint "runs with ... |
| `speicherslots`, `speicher_max` | all modules, motherboard/computer | more modules than slots or more GB than allowed |
| `formfaktor` | Mainboard, housing | the housing does not absorb the form factor |
| `gpu_laenge` | Graphics card, housing | the map is longer than the square |
| `netzteil` | CPU and graphics cards, power supply | the power is below the required + 75 W base load. Under +20 % reserve: "Fills with hint "just under |
| `laufwerke` | SSD/hard disk, housing/mainboard | there are more drives 2.5′′/3.5′′/M.2 than places |
| `anschluss` | Peripheral/ docking station/monitor, computer/graphic card/ docking station | there is no suitable connection. Thunderbolt is also known as USB-C, a newer Thunderbolt version also considered as older |
| `betriebssystem` | Software/Periphery/ docking station, computer | the operating system is not supported |

How the result comes about:

* Each rule provides "fits", "does not fit" or "unknown" with justification.
* If a feature is missing, the result is "unknown" and never "fits".
* The overall result is the worst.
* Without a connecting rule, there is no finding. A mouse next to a toner does not warn.

Use:

* Cart and package editor only show "does not fit" as a warning (`Bericht::warnungen`).
* The product page and the accessory proposal (COM-02) only offer articles that: **Safe** fit (`passt_sicher`At least one rule and everything "fits".

**Interpretations:**

* The rules are in the code and not in the database (rules `kompat-1`). So they are tested, versioned and signed in the release. Chapter 05 lists compatibility rules in the scheme `katalog`; there are the characteristics.
* Base load 75 W and reserve 20% of the power supply are assumptions. Please confirm or change.

## Stocks (migration 0008)

| Table | Contents |
|---|---|
| `lager.lager` | own stock; `pilgersdorf` is created (SV-16). `verkauf = false` for a pure spare part depot (Ch. 38) |
| `lager.lagerort` | Storage locations per warehouse |
| `lager.bestand` | Quantity per item and place of storage; never negative, never deleted |
| `lager.reservierung` | Reservations with expiration (G-04) and fixed assignments without expiration |
| `lager.umlagerung` | Relocation between lorry: not available on the move (LAG-01) |
| `lager.artikel_lagerregel` | ‘Minimum stock' (minimum stock ≥ 1, target stock, packaging unit) or ‘externally sufficient' |
| `einkauf.bestellung` | Supplier orders from the reorder proposal (status "created"; shipping follows with A-13) |

A distributor is **no storage**. Its reports in `einkauf.angebot` count only as "available externally".

How the free stock arises:

* **Freehold** = Stock − active reservations − fixed assignments, over all sales stocks.
* A stock correction under the reservations is allowed, because the count applies. The free stock will remain 0.
* Any inventory change of an item runs under a transaction lock. So two reservations never get the same piece.

Procedures and events:

| Procedure | Function | Event |
|---|---|---|
| Set the storage rule (admin level 2) | `lagerregel_setzen` | ADMIN_AKTION + LAGERREGEL_GEAENDERT |
| Incoming goods, whether or not for an order | `wareneingang` | WARENEINGANG |
| Stock correction with reason (Level 2) | `bestand_korrigieren` | ADMIN_AKTION + BESTAND_KORRIGIERT |
| Relocation in the camp / between Lägern | `umlagern`, `umlagerung_eingang` | UMLAGERUNG / UMLAGERUNG_START, UMLAGERUNG_EINGANG |
| Reservation (Order button) | `reservieren` | RESERVIERUNG_ANGELEGT |
| Mission accepted | `reservierung_fest` | RESERVIERUNG_FEST |
| Retreat, cancellation | `reservierung_freigeben` | RESERVIERUNG_FREIGEGEBEN |
| Timetable (each minute) | `reservierungen_ablaufen` | RESERVIERUNG_FREIGEGEBEN |
| Confirm re-order (Level 2) | `nachbestellung_bestaetigen` | ADMIN_AKTION + LIEFERANTENBESTELLUNG_ANGELEGT + AUFGABE_ABGESCHLOSSEN |

If the free stock is not enough for a reservation, report `reservieren` The rest is "to be procured." For several sales agents it first reserves in the warehouse with the most free stock. The choice of warehouses according to the way to the customer is in week 20 (Ch. 38).

**Published** goods only if each active warehouse has a warehouse rule. Services, subscriptions and packages do not need (`katalog.artikel.art`).

### Availability (K-07)

| Situation | Display |
|---|---|
| free own stock > 0 | "In stock (n pieces)" over 10 "In stock (more than 10)" |
| own inventory 0, an approved supplier with inventory > 0 and current notification | "Available in x to y days |
| other | "Currently not available" (RF-29) |
| ==References== B. O-94) | "Temporarily not available |
| not active or without price | Not on sale |

Which supplier counts:

* "Currently, it means: no older than the double feed interval (IMP-03) and no more than 48 h (A-25).
* The order of supplier choice applies to several suppliers, i.e. the category before delivery time.
* "No_source" is no lock. With its own inventory the article remains available.

**Interpretation:** The range y = x + 2 days is valid until the delivery forecast comes (Ch. 07, week 9).

### Minimum stock and reordering proposal

Checked after each change `mindestlager_pruefen` the rule per warehouse:

* If the free stock is below the minimum stock level, the open point "Minimum stock" is created. With a free stock of 0 it is "peering".
* The point is: quantity = target − free − ordered open, rounded up to the packaging unit. The supplier comes from the supplier's choice.
* If the situation is fixed, the point is "delayed".

What the admin can do:

* confirm, including with other quantities or suppliers,
* amend the minimum storage;
* reset the point to a date.

There is no automatic reorder (O-101).

**Interpretation:** The point only arises if freely + openly ordered is below the minimum storage level. Otherwise, any reservation would open a point already ordered.

## Open points (Ch. 48 §2)

* Types are a list in the code. `ppc-core aufgabentypen` gives the table for plan and help.
* Number `OP-<Jahr>-<laufend>`. There is only one open point per type and reference (unique index). A new report from the same location updates the item.
* Status: open, in work, deferred, done, lapsed. Journal: TASKS AND TASKS (with duration and IT-Ticket-ID).
* Ticket system: The column `ticket_status` is the queue (`ausstehend` → `angelegt` → `schliessen`). The IT ticket ID of the point is included in each admin action. The client to the IT ticket system comes with the Admin API.
* So far, the following are connected:
  * "Price release" (A-26): created with the proposal done by release or discard, lapsed when the price falls back into the protection rule; after expiry of the deadline "urgent".
  * "Minimum bearings were below."

## Tests

* `ppc-kompat`: 9 unit tests, including COM-01, slots, socket, unknown, power supply, drives, connectors, operating system, template.
* `ppc-lager`: 4 unit tests, including the K-07 table, RF-29, the 48h limit, category before delivery time and the reorder proposal.
* `ppc-aufgabe`: 1 unit test for the catalogue.
* Database tests in `ppc-lager/tests/lager_db.rs`:
  * K-07 with reservation, time-limit run, minimum stock, reset, IT ticket, reorder and receipt of goods for order,
  * LAG-01 relocation, stock correction and rights;
  * Service without storage rules.
* Database test in `ppc-katalog`: COM-01/COM-02 with the database. The price release test also checks the open points.

## Open

* Inventory per warehouse with count list and INVENTURE_DIFFERENZ (LAG-03), devaluation (LAG-04), storage value per location (LAG-05): week 20.
* Warehouse selection by way of customer (LAG-02): week 20.
* Serial numbers when goods are received and picking/picking: come with shipping and order.
* Client to the IT ticketing system (`POST /tickets`, `PATCH /tickets/{id}`), with the Admin API.
* Packages inherit the availability of their components: with the packages (week 8).
* AI proposals for compatibility: later, marked as "AI proposal"; the rule engine decides.
