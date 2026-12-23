> English version · [German source](../../../docs/schnittstellen/ticketsystem.md)

# IF-13 IT ticket system

Contract between PPCShop and the external IT ticket system (ShopPlan ch. 11 "Ticketschnittstelle", ch. 48 §2.3). Code: `crates/ppc-aufgabe` (`ticket`, `empfang`), commands in `ppc-core`. Tested against `ticket-sim` (ShopTest 0.4.0), not yet against the real system.

**Principle:** Decisions are made in the shop. The ticket follows the open item, never the other way round.

## Process

| Situation in the shop | What the shop does | `ticket_status` |
|---|---|---|
| new open item | `POST /tickets`, stores IT ticket ID and link | `ausstehend` → `angelegt` |
| deadline or priority changed | one comment in the ticket | `angelegt` |
| admin decides, or the item becomes obsolete | `PATCH` with `erledigt` or `hinfaellig`, plus decision, admin and time, or the reason | `schliessen` → `geschlossen` |
| item ends before a ticket was sent | nothing | `entfaellt` |

Here `geschlossen` means: the shop has handed over the closing. The latest status in the ticket system is in `aufgabe.ticket.status`.

| Situation in the ticket system, item in the shop still open | What the shop does |
|---|---|
| closing scheduled (`erledigt`) | reopens the ticket with the note that the decision in the shop is missing |
| finally `geschlossen` | creates exactly one follow-up ticket, `shop_ref` with suffix `.2`, `.3` … and a reference to the predecessor (RF-30) |
| `inaktiv`, `abgelaufen`, `in_arbeit` | shows the status with the item |
| question from a staff member | shows it with the item. If the item is already completed, a new open item of type "Betrieb" (operations) is created |

## Run (`ppc-core send-tickets`, every minute)

* Reads marked tickets with `GET`, creates missing ones, closes decided ones, reports changes. A notification triggers nothing by itself, it only marks the ticket for reading.
* Every ticket that is not closed is read every 6 hours, in case a notification was lost.
* Before the first `POST` the shop stores that it is sending. If the answer is lost, the same `shop_ref` is repeated. This way no second ticket is created.
* A comment with an unclear answer is not repeated, otherwise it would appear twice in the ticket.
* On an outage, a wrong signature, a blocked address or throttling the run ends. The ticket concerned waits 1, 2, 4, 8, then 15 minutes each time. The item still appears immediately in `open-items`, with the latest error.
* At most 90 calls per run and only one run at a time.
* Exit 0 is fine, 1 if a ticket was not transferred.

## Receiver (`ppc-core receive-tickets`)

`POST /hooks/tickets`, body `{id, event, zeit, daten}` up to 64 KB. A separate process on `127.0.0.1:8097` behind sedat, with the database role `ppc_ticket`. It may only store notifications and mark tickets.

| Answer | Meaning |
|---|---|
| 204 | stored durably, also for a repeated `id` |
| 400 | body unusable |
| 401 | wrong signature, time off by more than 300 s, or a header is missing |
| 409 | nonce already used |
| 404, 405, 413 | wrong path, wrong method, too large |
| 503 | database not reachable, the ticket system repeats |

## Signature

Headers `X-PPC-Zeit`, `X-PPC-Nonce`, `X-PPC-Signatur`. HMAC-SHA-256 (hex) over `METHOD\nPATH_WITH_QUERY\nTIME\nNONCE\nSHA256_HEX(BODY)`. A separate key for each direction, at least 32 characters. sedat must not rewrite the path, it is part of the signature.

## What is transferred

Sentence of the open item, possible decisions, deadline, admin level, reference and customer number. The customer number comes from `daten.kundennummer` of the item, otherwise from `PPC_TICKET_KUNDE`. No names, mail addresses or phone numbers: whoever creates an open item must not write them into the sentence.

## Setup

| Variable | Purpose |
|---|---|
| `PPC_TICKET_URL` | address without a path, only `https://` (`http://` only on this computer) |
| `PPC_TICKET_GEHEIMNIS` | file with the key shop → ticket system |
| `PPC_TICKET_KUNDE` | customer number of the shop in the ticket system |
| `PPC_TICKET_ADMIN_URL` | optional: start of the admin page for the link in the ticket |
| `PPC_TICKET_CA` | optional: own root certificate (PEM) |
| `PPC_TICKET_WEBHOOK_GEHEIMNIS` | file with the second key, ticket system → shop |
| `PPC_TICKET_ADRESSE` | receiver, default `127.0.0.1:8097` |

1. Put the keys into files that only the respective service can read.
2. `ALTER ROLE ppc_ticket LOGIN` for the receiver, `PPC_DATABASE_URL` with this role in `/etc/ppcshop/ticket-empfang.env`.
3. `ppc-core check-ticket-system` checks reachability and signature.
4. Install the units from `betrieb/systemd/`: `ppc-tickets.service`, `ppc-tickets.timer`, `ppc-ticket-empfang.service`.
5. In sedat, route `/hooks/tickets` to the receiver and allow only the address of the ticket system.

## Interpretations (confirmed on 24.12.2026)

* **TIC-01:** An expired ticket (`ticket.frist`) creates no additional task. The open item already is the task and shows the status.
* **TIC-02:** A question about a completed item creates a new open item of type "Betrieb".
* **TIC-03:** After errors the shop waits at most 15 minutes before the next attempt, and every ticket is reconciled every 6 hours.

## Open

* Acceptance with the real ticket system in both directions (O-24).
* Link "IT-Ticket ID" with every admin action in the web interface: with AP-6. ID and link are stored, `ppc-core open-items` shows both.
* Mail to the support mailbox when the ticket system is down: with mail delivery (AP-12).
* `DELETE /kunden/{nummer}` for an erasure request and the ticket list in the customer account: with customer management.
