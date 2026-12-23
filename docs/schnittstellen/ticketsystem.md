# IF-13 IT-Ticketsystem

Vertrag zwischen PPCShop und dem externen IT-Ticketsystem (ShopPlan Kap. 11 „Ticketschnittstelle“, Kap. 48 §2.3). Code: `crates/ppc-aufgabe` (`ticket`, `empfang`), Befehle in `ppc-core`. Geprüft gegen `ticket-sim` (ShopTest 0.4.0), noch nicht gegen das echte System.

**Grundsatz:** Entschieden wird im Shop. Das Ticket folgt dem offenen Punkt, nie umgekehrt.

## Ablauf

| Lage im Shop | Was der Shop tut | `ticket_status` |
|---|---|---|
| neuer offener Punkt | `POST /tickets`, speichert IT-Ticket-ID und Link | `ausstehend` → `angelegt` |
| Frist oder Priorität geändert | ein Kommentar im Ticket | `angelegt` |
| Admin entscheidet, oder der Punkt wird hinfällig | `PATCH` mit `erledigt` oder `hinfaellig`, dazu Entscheidung, Admin und Zeitpunkt oder der Grund | `schliessen` → `geschlossen` |
| Punkt endet, bevor ein Ticket gesendet wurde | nichts | `entfaellt` |

`geschlossen` heißt hier: Der Shop hat den Abschluss übergeben. Den letzten Status im Ticketsystem zeigt `aufgabe.ticket.status`.

| Lage im Ticketsystem, Punkt im Shop noch offen | Was der Shop tut |
|---|---|
| Abschluss vorgemerkt (`erledigt`) | öffnet das Ticket wieder, Hinweis „Entscheidung im Shop fehlt“ |
| endgültig `geschlossen` | legt genau ein Folgeticket an, `shop_ref` mit Zusatz `.2`, `.3` … und Bezug zum Vorgänger (RF-30) |
| `inaktiv`, `abgelaufen`, `in_arbeit` | zeigt den Status beim Punkt |
| Rückfrage eines Mitarbeiters | zeigt sie beim Punkt. Ist der Punkt schon abgeschlossen, entsteht ein neuer offener Punkt „Betrieb“ |

## Lauf (`ppc-core tickets-senden`, jede Minute)

* Liest vorgemerkte Tickets mit `GET`, legt fehlende an, schließt entschiedene, meldet Änderungen. Eine Rückmeldung löst selbst nichts aus, sie merkt das Ticket nur zum Lesen vor.
* Jedes nicht geschlossene Ticket wird alle 6 Stunden gelesen, falls eine Rückmeldung verloren ging.
* Vor dem ersten `POST` wird gespeichert, dass gesendet wird. Geht die Antwort verloren, wird dieselbe `shop_ref` wiederholt. So entsteht kein zweites Ticket.
* Ein Kommentar mit unklarer Antwort wird nicht wiederholt, er stünde sonst doppelt im Ticket.
* Bei Ausfall, falscher Signatur, gesperrter Adresse oder Drosselung endet der Lauf. Das betroffene Ticket wartet 1, 2, 4, 8, dann je 15 Minuten. Der Punkt steht trotzdem sofort in `offene-punkte`, mit dem letzten Fehler.
* Höchstens 90 Aufrufe je Lauf und nur ein Lauf gleichzeitig.
* Exit 0 in Ordnung, 1 wenn ein Ticket nicht übertragen wurde.

## Empfang (`ppc-core tickets-empfangen`)

`POST /hooks/tickets`, Körper `{id, event, zeit, daten}` bis 64 KB. Eigener Prozess auf `127.0.0.1:8097` hinter sedat, mit der Datenbankrolle `ppc_ticket`. Sie darf nur Meldungen ablegen und Tickets vormerken.

| Antwort | Bedeutung |
|---|---|
| 204 | dauerhaft gespeichert, auch bei wiederholter `id` |
| 400 | Körper unbrauchbar |
| 401 | Signatur falsch, Zeit mehr als 300 s daneben oder Kopfzeile fehlt |
| 409 | Nonce schon benutzt |
| 404, 405, 413 | falscher Pfad, falsche Methode, zu groß |
| 503 | Datenbank nicht erreichbar, das Ticketsystem wiederholt |

## Signatur

Kopfzeilen `X-PPC-Zeit`, `X-PPC-Nonce`, `X-PPC-Signatur`. HMAC-SHA-256 (Hex) über `METHODE\nPFAD_MIT_ABFRAGE\nZEIT\nNONCE\nSHA256_HEX(KÖRPER)`. Je Richtung ein eigener Schlüssel mit mindestens 32 Zeichen. sedat darf den Pfad nicht umschreiben, er ist Teil der Signatur.

## Was übertragen wird

Satz des offenen Punkts, mögliche Entscheidungen, Frist, Admin-Stufe, Bezug und Kundennummer. Die Kundennummer kommt aus `daten.kundennummer` des Punkts, sonst aus `PPC_TICKET_KUNDE`. Keine Namen, Mailadressen oder Telefonnummern: Wer einen offenen Punkt anlegt, darf sie nicht in den Satz schreiben.

## Einrichtung

| Variable | Zweck |
|---|---|
| `PPC_TICKET_URL` | Adresse ohne Pfad, nur `https://` (`http://` nur auf diesem Rechner) |
| `PPC_TICKET_GEHEIMNIS` | Datei mit dem Schlüssel Shop → Ticketsystem |
| `PPC_TICKET_KUNDE` | Kundennummer des Shops im Ticketsystem |
| `PPC_TICKET_ADMIN_URL` | wahlweise: Anfang der Admin-Seite für den Link im Ticket |
| `PPC_TICKET_CA` | wahlweise: eigenes Wurzelzertifikat (PEM) |
| `PPC_TICKET_WEBHOOK_GEHEIMNIS` | Datei mit dem zweiten Schlüssel, Ticketsystem → Shop |
| `PPC_TICKET_ADRESSE` | Empfang, Vorgabe `127.0.0.1:8097` |

1. Schlüssel in Dateien legen, die nur der jeweilige Dienst lesen darf.
2. `ALTER ROLE ppc_ticket LOGIN` für den Empfang, `PPC_DATABASE_URL` mit dieser Rolle in `/etc/ppcshop/ticket-empfang.env`.
3. `ppc-core ticketsystem-pruefen` prüft Erreichbarkeit und Signatur.
4. Einheiten aus `betrieb/systemd/` einrichten: `ppc-tickets.service`, `ppc-tickets.timer`, `ppc-ticket-empfang.service`.
5. In sedat `/hooks/tickets` auf den Empfang leiten und nur die Adresse des Ticketsystems zulassen.

## Auslegungen (bestätigt am 24.12.2026)

* **TIC-01:** Ein abgelaufenes Ticket (`ticket.frist`) erzeugt keine zusätzliche Aufgabe. Der offene Punkt ist schon die Aufgabe und zeigt den Status.
* **TIC-02:** Eine Rückfrage zu einem abgeschlossenen Punkt erzeugt einen neuen offenen Punkt „Betrieb“.
* **TIC-03:** Nach Fehlern wartet der Shop höchstens 15 Minuten bis zum nächsten Versuch, jedes Ticket wird alle 6 Stunden abgeglichen.

## Offen

* Abnahme mit dem echten Ticketsystem in beide Richtungen (O-24).
* Link „IT-Ticket ID“ bei jeder Admin-Aktion in der Weboberfläche: mit AP-6. Gespeichert sind ID und Link, `ppc-core offene-punkte` zeigt beide.
* Mail an das Support-Postfach bei Ausfall des Ticketsystems: mit dem Mailversand (AP-12).
* `DELETE /kunden/{nummer}` bei einem Löschantrag und die Ticketliste im Kundenkonto: mit der Kundenverwaltung.
