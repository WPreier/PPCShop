> English version · [German source](../../docs/kunden-auftraege.md)

# Customers and orders on invoice

Work package AP-5, data model and processes without a web interface. Author: Claude on behalf of Wolfgang Preier, 23.12.2026. Implemented according to ShopPlan ch. 20 (customer account), 35 SV-05 (budgets and approvals), 39 (data classes), 42 (order status), 47 A-05 to A-08 (checkout, order, approvals) and 53 phase 1 (direct customers on invoice only).

| Component | Content |
|---|---|
| `ppc-kunde` | Account for a company or a private person, users with role, approval right and budget, addresses, conditions, lock, deletion request |
| `ppc-auftrag` | Checkout state with check chain, order, company approval, PPC approval, acceptance, withdrawal, cancellation, deadlines |
| `ppc-katalog::nachweis` | check decision from CRADiPa per product and country, with validity |
| Migration 0023 | Schemas `kunde`, `kunde_gesperrt` and `auftrag`, table `preis.kundenkondition`, number series `BE` |
| Migration 0025 | product revision, evidence, weight and dimensions, opening hours, highest limits, agreement per customer |
| `ppc-core expire-orders` (`bestellungen-ablaufen`) | ends orders whose approval deadline has passed, meant for a timer every minute |
| `ppc-core check-evidence` (`nachweise-pruefen`) | compares the evidence with CRADiPa and reports blocked products, meant for a timer once a day |

The ShopLab tables (`katalog.lab_*`, `portal.*`) and their processes are unchanged. They are a simulation and are not taken over.

## Customer

* The customer number (`k-10001`, `k-10002` …) comes from the number register (migration 0017) and is never given out twice. The journal contains only this number.
* A new account cannot order yet. It needs the confirmation (`KONTO_BESTAETIGT`) and approved purchase on invoice (`KUNDENREGEL_GEAENDERT`, admin level 3 with passkey).
* Defaults: order limit €1,000, payment term 14 days, no cash discount, no immediate acceptance.
* Roles in a company account: owner (`inhaber`), admin, order placer (`besteller`), accounting (`buchhaltung`), reader (`leser`). Only the owner or PPC grants the approval right. A reader cannot have it.
* Budgets apply per user and to the whole company, each per calendar month. No budget means unlimited, €0 means every order needs approval.
* Conditions: a discount on everything, on a group or on a product, or a fixed price per product. The minimum surcharge always remains the lower limit.
* A locked customer cannot order. The lock has fixed reasons: late payment, review, misuse, customer request.

## Order

1. **Checkout state.** `kassenstand` checks account, role, products, quantity, availability, address, payment method, budget, evidence, highest limits and order limit. It calculates prices and tax and forms a checksum over everything the customer sees.
2. **Order button.** `bestellen` calculates again in the same transaction. If the checksum no longer matches, no order is created and the customer sees the new state. The same key always gives only one order.
3. **Price and goods.** The price is fixed from the order button on (O-93). Items cannot be changed in the database. Own stock is reserved at once, the rest is recorded in the item as still to be procured.
4. **Approvals.** The company decides first, then PPC. If no approval is needed, the order is accepted at once and the reservation becomes fixed.

| Status | Meaning | Deadline |
|---|---|---|
| `wartet_firma` | the budget is not sufficient, the company decides | 14 days; after 10 days a hint under "Offene Punkte" (open items) |
| `wartet_ppc` | above the order limit, PPC decides (admin level 2, open item for the order approval) | 2 days on which PPC can be reached; "urgent" on the last of them |
| `angenommen` | contract concluded (`AUFTRAG_ANGENOMMEN`) | |
| `abgeschlossen` | delivered and paid; set by later modules | |
| `zurueckgezogen` | withdrawn by the customer before acceptance | |
| `erloschen` | rejected or deadline passed | |
| `storniert` | cancelled by PPC after acceptance (admin level 3), only without invoice and payment | |

* Decision makers and customer admins approve on equal terms, the first decision counts. PPC can also decide for the company (admin level 2).
* Someone else approves your own order, unless nobody else has the approval right. An order entered by PPC is approved for the company by a different PPC admin.
* If the customer has been locked in the meantime or purchase on invoice has been withdrawn, a waiting order can only be rejected.
* Every end of an order releases the reserved goods and closes the open items.
* Simultaneous orders of the same customer run one after the other. Nobody can therefore use a budget or order limit twice, and exactly one customer gets the last piece.

## Highest limits per order

| Limit | Value |
|---|---|
| Invoice | €2,000 including tax |
| Bank transfer and Stripe | €5,000 including tax |
| Card, Klarna, PayPal for private customers | €1,000 including tax (decision of 16.12.2026) |
| Volume | 0.5 m³ with packaging |
| Weight | 250 kg with packaging |

* An order exactly at the limit is still possible. Above it the customer sees that the order has to be arranged with PPC.
* An **agreement** raises the limits for one customer until a date (`vereinbarung_setzen`, admin level 3).
* The general values are stored in `betrieb.hoechstgrenze` and can be changed with admin level 3 (`hoechstgrenzen_setzen`).
* The order limit of €1,000 for all open orders together remains next to it. It only requires an approval by PPC.
* For now payment is only by invoice. The other values are stored and apply as soon as those payment methods exist.

## Opening hours of PPC

Monday to Thursday, 9:00 to 17:00 Vienna time, not on nationwide public holidays in Austria, Germany or Hungary. In Hungary 24 December counts as well. The values are stored in `betrieb.erreichbarkeit` and can be changed with admin level 3 (`erreichbarkeit_setzen`).

* **Approval by PPC:** the deadline counts only these days. An order placed on Thursday at 10:00 has to be decided by Tuesday at 10:00. Outside the hours the deadline starts with the next opening.
* **New users:** customers add users only during these hours, PPC at any time.
* **Shipping:** `versand_pruefen` allows picking and handover only during these hours. The shipping module, which does not exist yet, has to call it.
* The customer can order at any time.

## Product revision, source and evidence

* **Revision:** every change of name, description, manufacturer, numbers, attributes, supplier, weight or dimensions creates a new, unchangeable version in `katalog.artikel_revision`. The database does this itself, no matter which program changes the product.
* **Evidence:** per product and country, `katalog.nachweis` holds the traffic light from CRADiPa, the hash of the file, the rule version, the time of the check and the validity. The file itself stays in CRADiPa. The latest check always counts.
* **Order item:** it stores the revision, the evidence and the supplier of the goods that do not come from own stock.

| Evidence | Result |
|---|---|
| green | can be ordered |
| yellow | can be ordered, plus an open item |
| red, expired or missing | item blocked, plus an urgent open item |
| manufacturer, part number or GTIN changed since | item blocked until the new check |

It is checked in the checkout, at the order button, at every approval and before shipping. A product with red, outdated or expired evidence cannot be published. Without evidence it can be shown, but not ordered. Services need no evidence.

`ppc-core check-evidence` asks CRADiPa once a day about every product on sale. Only a changed decision or the renewal in the last 7 days is stored. If CRADiPa is down, the stored evidence counts until its end. Setup:

| Variable | Purpose |
|---|---|
| `PPC_CRADIPA_URL` | address of CRADiPa; without it only the validity is checked |
| `PPC_CRADIPA_GEHEIMNIS` | file with the shared key |
| `PPC_CRADIPA_CLIENT` | optional, default `ppcshop` |
| `PPC_CRADIPA_CA` | optional, own root certificate |

## Warning for prices below the minimum surcharge

If the checkout has to raise a customer price to the minimum surcharge, one open item "customer price below the minimum surcharge" is created per customer and product, and with it an IT ticket. The administration shows open items above every page after sign-in. If an admin decides to leave the price, the same case only comes back when prices change. Once the condition fits again, the item closes at the next checkout.

## Data protection (ch. 39)

* Names and addresses are stored only in `kunde.*`, `preis.kundenkondition`, `auftrag.angaben` and `kunde_gesperrt.zuordnung`. Journal, order and open items contain only numbers.
* Every table names its data class and retention period in its comment. A test requires this for every new table of these schemas.
* **Deletion request** (`loeschen`): with open orders nothing is deleted, and the function reports what is still open. Otherwise account, users, addresses and conditions are gone at once. Orders and documents stay without names.
* The assignment to the person is then locked in `kunde_gesperrt`, for seven years from the end of the year, or ten years for deliveries to other EU countries. The shop cannot read it, and the database refuses to delete it before the date.
* The deletion register records number, time, scope and checksum of the request.

## Interpretations

The plan leaves these points open. **Wolfgang Preier confirmed A-AUF-01 to A-AUF-09 on 23.12.2026**, with instructions on A-AUF-04, opening hours and highest limits, which are described above and included here. A-AUF-12 has also been confirmed since 24.12.2026. A-AUF-10, A-AUF-11, A-AUF-13 and A-AUF-14 are new and not confirmed yet.

| No. | Interpretation |
|---|---|
| A-AUF-01 | Orders have their own number series `BE-YYYY-NNNNNN`. `AU` already belongs to the order confirmation. |
| A-AUF-02 | The monthly budget counts all orders of the calendar month including tax, also waiting ones, without rejected and cancelled ones. |
| A-AUF-03 | The full amount of every accepted or waiting order counts towards the order limit until bank matching (AP-7) records payments. |
| A-AUF-04 | If a fixed price or discount is below the minimum surcharge, the price with minimum surcharge applies. The administration shows a warning, and an IT ticket is created. ShopLab blocks the product in this case. |
| A-AUF-05 | Tax is calculated from the net total per tax rate as on the invoice, not per piece. |
| A-AUF-06 | Working days are Monday to Friday without Austrian public holidays. For the approval deadline of PPC only those days count on which PPC can be reached. |
| A-AUF-07 | At most 9,999 pieces per product and 200 items per order, plus the highest limits for amount, volume and weight. For now delivery only within Austria. |
| A-AUF-08 | With a deletion request the addresses of the orders also move into the locked assignment. Without an order or document nothing is kept. |
| A-AUF-09 | If PPC entered an order for a company and its budget is exceeded, the company or another PPC admin approves it, not the person who entered it. |
| A-AUF-10 | "Registration of new users" means: customers add new users only during opening hours. Existing users sign in and order at any time. |
| A-AUF-11 | The highest limits apply per order and include tax. An agreement applies per customer until a date, not per order. |
| A-AUF-12 | The €5,000 replace the former "no limit" for bank transfer and Stripe. The €1,000 for private customers with card, Klarna or PayPal remain. |
| A-AUF-13 | Goods without weight and dimensions cannot be ordered, because the limits could not be checked otherwise. |
| A-AUF-14 | CRADiPa gives no end date. Evidence therefore counts for 30 days from the check and is renewed in the last 7 days. |

## Still open

* **Reason for a rejection by the company:** it belongs in the mail to the person who ordered and is not stored until mails are sent.
* **Files in CRADiPa:** the check asks for existing files. Creating a file from the manufacturer's data still needs the input form (AP-6). Until then goods without a file cannot be ordered.
* **Shipping:** the shipping module has to call `versand_pruefen` for picking and handover.
* Input forms for weight and dimensions, opening hours, highest limits and agreements (AP-6).
* Delivery type, delivery costs and delivery date (K-12 to K-15), offers, promotion codes and vouchers, subscriptions and bundles, other countries and OSS.
* Mails and order confirmation as PDF, endpoints of the admin API (AP-6), incoming payments and dunning run with automatic lock (AP-7).
* Replaying the deletion register after a restore (DSG-05) and storing it in the WORM storage, inactive accounts (DSG-03), lifelong customer file (DSG-04).
* Schedule on the server for `expire-orders`, `check-evidence` and the daily clean-up of `kunde_gesperrt`. Until then the functions are used only in tests.

## Tests

`ci/db-test.sh` runs `kunde_db` and `auftrag_db` against PostgreSQL. Covered, each without mails and web pages: ZAH-14, ZAH-15, ZAH-24, KON-06, KON-11, KON-12, VK-01, VK-07 to VK-10, VK-14, VK-22 to VK-24, VK-26 to VK-28, RF-01, RF-05, RF-06, RF-10 to RF-12, RF-18, RF-21, PH-02, DSG-01 and DSG-07. In addition there are tests for highest limits, opening hours, price warning and evidence; ShopPlan has no scenarios for them yet.
