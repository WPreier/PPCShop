# Kunden und Aufträge auf Rechnung

Arbeitspaket AP-5, Datenmodell und Abläufe ohne Weboberfläche. Autor: Claude im Auftrag von Wolfgang Preier, 23.12.2026. Umgesetzt nach ShopPlan Kap. 20 (Kundenkonto), 35 SV-05 (Budgets und Freigaben), 39 (Datenklassen), 42 (Auftragsstatus), 47 A-05 bis A-08 (Kasse, Bestellung, Freigaben) und 53 Phase 1 (Direktkunden nur auf Rechnung).

| Baustein | Inhalt |
|---|---|
| `ppc-kunde` | Konto für Firma oder Privat, Benutzer mit Rolle, Freigaberecht und Budget, Adressen, Konditionen, Sperre, Löschantrag |
| `ppc-auftrag` | Kassenstand mit Prüfkette, Bestellung, Firmenfreigabe, PPC-Freigabe, Annahme, Rückzug, Storno, Fristen |
| `ppc-katalog::nachweis` | Prüfentscheidung aus CRADiPa je Artikel und Land, mit Gültigkeit |
| Migration 0023 | Schemas `kunde`, `kunde_gesperrt` und `auftrag`, Tabelle `preis.kundenkondition`, Nummernkreis `BE` |
| Migration 0025 | Artikelrevision, Nachweis, Gewicht und Maße, Erreichbarkeit, Höchstgrenzen, Vereinbarung je Kunde |
| `ppc-core bestellungen-ablaufen` (`expire-orders`) | beendet Bestellungen mit abgelaufener Freigabefrist, für einen Timer jede Minute |
| `ppc-core nachweise-pruefen` (`check-evidence`) | gleicht die Nachweise mit CRADiPa ab und meldet gesperrte Artikel, für einen Timer einmal täglich |

Die ShopLab-Tabellen (`katalog.lab_*`, `portal.*`) und ihre Abläufe bleiben unverändert. Sie sind eine Simulation und werden nicht übernommen.

## Kunde

* Die Kundennummer (`k-10001`, `k-10002` …) kommt aus dem Nummernregister (Migration 0017) und wird nie ein zweites Mal vergeben. Nur sie steht im Journal.
* Ein neues Konto kann noch nicht bestellen. Nötig sind die Bestätigung (`KONTO_BESTAETIGT`) und der freigegebene Rechnungskauf (`KUNDENREGEL_GEAENDERT`, Admin-Stufe 3 mit Passkey).
* Standard: Bestellgrenze 1.000 €, Zahlungsziel 14 Tage, kein Skonto, keine Sofortannahme.
* Rollen im Firmenkonto: Inhaber, Admin, Besteller, Buchhaltung, Leser. Das Freigaberecht vergibt nur der Inhaber oder PPC. Ein Leser kann es nicht bekommen.
* Budgets gelten je Benutzer und für die ganze Firma, jeweils im Kalendermonat. Kein Budget heißt unbegrenzt, 0 € heißt: Jede Bestellung braucht eine Freigabe.
* Konditionen: Rabatt auf alles, auf eine Gruppe oder auf einen Artikel, oder ein Festpreis je Artikel. Der Mindestaufschlag bleibt immer die Untergrenze.
* Ein gesperrter Kunde kann nicht bestellen. Die Sperre kennt feste Gründe: Zahlungsverzug, Prüfung, Missbrauch, Kundenwunsch.

## Bestellung

1. **Kassenstand.** `kassenstand` prüft Konto, Rolle, Artikel, Menge, Verfügbarkeit, Adresse, Zahlart, Budget, Nachweis, Höchstgrenzen und Bestellgrenze. Er rechnet Preise und Steuer und bildet eine Prüfsumme über alles, was der Kunde sieht.
2. **Bestellbutton.** `bestellen` rechnet in derselben Transaktion neu. Stimmt die Prüfsumme nicht mehr, entsteht keine Bestellung, und der Kunde sieht den neuen Stand. Der gleiche Schlüssel ergibt immer nur eine Bestellung.
3. **Preis und Ware.** Der Preis ist ab dem Bestellbutton festgeschrieben (O-93). Positionen sind in der Datenbank unveränderlich. Eigener Bestand wird sofort reserviert, der Rest steht als „zu beschaffen“ in der Position.
4. **Freigaben.** Zuerst entscheidet die Firma, danach PPC. Ohne nötige Freigabe wird die Bestellung sofort angenommen, die Reservierung ist dann fest.

| Status | Bedeutung | Frist |
|---|---|---|
| `wartet_firma` | Budget reicht nicht, die Firma entscheidet | 14 Tage; nach 10 Tagen Hinweis unter „Offene Punkte“ |
| `wartet_ppc` | über der Bestellgrenze, PPC entscheidet (Admin-Stufe 2, offener Punkt „Bestellfreigabe“) | 2 Tage, an denen PPC erreichbar ist; am letzten davon „dringend“ |
| `angenommen` | Vertrag geschlossen (`AUFTRAG_ANGENOMMEN`) | |
| `abgeschlossen` | geliefert und bezahlt; setzen spätere Module | |
| `zurueckgezogen` | vom Kunden vor der Annahme zurückgezogen | |
| `erloschen` | abgelehnt oder Frist abgelaufen | |
| `storniert` | von PPC nach der Annahme storniert (Admin-Stufe 3), nur ohne Rechnung und Zahlung | |

* Entscheider und Kunden-Admins geben gleichberechtigt frei, die erste Entscheidung gilt. Auch PPC kann für die Firma entscheiden (Admin-Stufe 2).
* Die eigene Bestellung gibt jemand anderer frei, außer es gibt sonst niemanden mit Freigaberecht. Eine von PPC erfasste Bestellung gibt für die Firma ein anderer PPC-Admin frei.
* Ist der Kunde inzwischen gesperrt oder der Rechnungskauf entzogen, lässt sich eine wartende Bestellung nur noch ablehnen.
* Jedes Ende gibt die reservierte Ware frei und schließt die offenen Punkte.
* Gleichzeitige Bestellungen desselben Kunden laufen nacheinander. Deshalb kann niemand Budget oder Bestellgrenze doppelt nutzen, und das letzte Stück bekommt genau ein Kunde.

## Höchstgrenzen je Bestellung

| Grenze | Wert |
|---|---|
| Rechnung | 2.000 € brutto |
| Überweisung und Stripe | 5.000 € brutto |
| Karte, Klarna, PayPal bei Privaten | 1.000 € brutto (Entscheidung vom 16.12.2026) |
| Volumen | 0,5 m³ mit Verpackung |
| Gewicht | 250 kg mit Verpackung |

* Genau an der Grenze ist die Bestellung noch möglich. Darüber sieht der Kunde, dass er sie mit PPC vereinbaren muss.
* Eine **Vereinbarung** hebt die Grenzen für einen Kunden bis zu einem Datum an (`vereinbarung_setzen`, Admin-Stufe 3).
* Die allgemeinen Werte stehen in `betrieb.hoechstgrenze` und lassen sich mit Admin-Stufe 3 ändern (`hoechstgrenzen_setzen`).
* Die Bestellgrenze von 1.000 € für alle offenen Bestellungen zusammen bleibt daneben bestehen. Sie verlangt nur eine Freigabe durch PPC.
* Bezahlt wird derzeit nur auf Rechnung. Die anderen Werte sind hinterlegt und gelten, sobald es die Zahlarten gibt.

## Erreichbarkeit von PPC

Montag bis Donnerstag, 9:00 bis 17:00 Uhr Wiener Zeit, nicht an bundesweiten Feiertagen in Österreich, Deutschland oder Ungarn. In Ungarn zählt auch der 24. Dezember dazu. Die Werte stehen in `betrieb.erreichbarkeit` und lassen sich mit Admin-Stufe 3 ändern (`erreichbarkeit_setzen`).

* **Freigabe durch PPC:** Die Frist zählt nur diese Tage. Eine Bestellung vom Donnerstag um 10 Uhr muss bis Dienstag um 10 Uhr entschieden sein. Außerhalb der Zeiten beginnt die Frist mit der nächsten Öffnung.
* **Neue Benutzer:** Kunden legen Benutzer nur in diesen Zeiten an, PPC jederzeit.
* **Versand:** `versand_pruefen` lässt Kommissionierung und Übergabe nur in diesen Zeiten zu. Aufrufen muss es das Versandmodul, das noch fehlt.
* Bestellen kann der Kunde jederzeit.

## Artikelrevision, Bezugsquelle und Nachweis

* **Revision:** Jede Änderung an Name, Beschreibung, Hersteller, Nummern, Merkmalen, Lieferant, Gewicht oder Maßen erzeugt in `katalog.artikel_revision` einen neuen, unveränderlichen Stand. Das erledigt die Datenbank selbst, egal welches Programm den Artikel ändert.
* **Nachweis:** `katalog.nachweis` hält je Artikel und Land die Ampel aus CRADiPa, den Hash der Akte, den Regelstand, die Prüfzeit und die Gültigkeit fest. Die Akte selbst bleibt in CRADiPa. Es gilt immer die jüngste Prüfung.
* **Auftragsposition:** Sie speichert Revision, Nachweis und den Lieferanten der Ware, die nicht aus eigenem Bestand kommt.

| Nachweis | Folge |
|---|---|
| grün | bestellbar |
| gelb | bestellbar, dazu ein offener Punkt |
| rot, abgelaufen oder fehlend | Position gesperrt, dazu ein dringender offener Punkt |
| Hersteller, Herstellernummer oder GTIN seither geändert | Position gesperrt bis zur neuen Prüfung |

Geprüft wird beim Kassenstand, beim Bestellbutton, bei jeder Freigabe und vor dem Versand. Veröffentlichen lässt sich ein Artikel mit rotem, veraltetem oder abgelaufenem Nachweis nicht. Ohne Nachweis kann er angezeigt, aber nicht bestellt werden. Dienstleistungen brauchen keinen Nachweis.

`ppc-core nachweise-pruefen` fragt CRADiPa täglich zu jedem Artikel im Verkauf. Gespeichert wird nur eine geänderte Entscheidung oder die Verlängerung in den letzten 7 Tagen. Fällt CRADiPa aus, gilt der gespeicherte Nachweis bis zu seinem Ende. Einrichtung:

| Variable | Zweck |
|---|---|
| `PPC_CRADIPA_URL` | Adresse von CRADiPa; ohne sie wird nur die Gültigkeit geprüft |
| `PPC_CRADIPA_GEHEIMNIS` | Datei mit dem gemeinsamen Schlüssel |
| `PPC_CRADIPA_CLIENT` | optional, Vorgabe `ppcshop` |
| `PPC_CRADIPA_CA` | optional, eigenes Wurzelzertifikat |

## Warnung bei Preisen unter dem Mindestaufschlag

Muss die Kasse einen Kundenpreis auf den Mindestaufschlag anheben, entsteht je Kunde und Artikel ein offener Punkt „Kundenpreis unter dem Mindestaufschlag“ und damit automatisch ein IT-Ticket. Die Administration zeigt offene Punkte nach der Anmeldung über jeder Seite. Entscheidet ein Admin, den Preis zu belassen, meldet sich derselbe Fall erst bei geänderten Preisen wieder. Passt die Kondition wieder, schließt sich der Punkt beim nächsten Kassenstand.

## Datenschutz (Kap. 39)

* Namen und Adressen stehen nur in `kunde.*`, `preis.kundenkondition`, `auftrag.angaben` und `kunde_gesperrt.zuordnung`. Journal, Bestellung und offene Punkte enthalten nur Nummern.
* Jede Tabelle nennt Datenklasse und Frist in ihrem Kommentar. Ein Test verlangt das für jede neue Tabelle dieser Schemas.
* **Löschantrag** (`loeschen`): Mit offenen Bestellungen wird nichts gelöscht, sondern gemeldet, was noch offen ist. Sonst sind Konto, Benutzer, Adressen und Konditionen sofort weg. Bestellungen und Belege bleiben ohne Namen.
* Die Zuordnung zur Person liegt danach gesperrt in `kunde_gesperrt`, sieben Jahre ab Jahresende, bei Lieferung in andere EU-Länder zehn Jahre. Der Shop kann sie nicht lesen, und die Datenbank verweigert das Löschen vor der Frist.
* Das Löschregister hält Nummer, Zeitpunkt, Umfang und Prüfsumme des Antrags fest.

## Auslegungen

Der Plan lässt diese Punkte offen. **A-AUF-01 bis A-AUF-09 hat Wolfgang Preier am 23.12.2026 bestätigt**, mit den Vorgaben zu A-AUF-04, Erreichbarkeit und Höchstgrenzen, die oben beschrieben und hier eingearbeitet sind. A-AUF-12 ist seit 24.12.2026 ebenfalls bestätigt. A-AUF-10, A-AUF-11, A-AUF-13 und A-AUF-14 sind neu und noch nicht bestätigt.

| Nr. | Auslegung |
|---|---|
| A-AUF-01 | Bestellungen haben einen eigenen Nummernkreis `BE-JJJJ-NNNNNN`. `AU` gehört schon der Auftragsbestätigung. |
| A-AUF-02 | Das Monatsbudget zählt brutto alle Bestellungen des Kalendermonats, auch wartende, ohne abgelehnte und stornierte. |
| A-AUF-03 | Zur Bestellgrenze zählt der volle Betrag jeder angenommenen oder wartenden Bestellung, bis der Bankabgleich (AP-7) Zahlungen einträgt. |
| A-AUF-04 | Liegt ein Festpreis oder Rabatt unter dem Mindestaufschlag, gilt der Preis mit Mindestaufschlag. Die Administration zeigt eine Warnung, und es entsteht ein IT-Ticket. ShopLab sperrt den Artikel in diesem Fall. |
| A-AUF-05 | Die Steuer wird wie auf der Rechnung aus der Nettosumme je Steuersatz gerechnet, nicht je Stück. |
| A-AUF-06 | Werktage sind Montag bis Freitag ohne österreichische Feiertage. Für die Freigabefrist von PPC zählen davon nur die Tage, an denen PPC erreichbar ist. |
| A-AUF-07 | Höchstens 9.999 Stück je Artikel und 200 Positionen je Bestellung, dazu die Höchstgrenzen für Betrag, Volumen und Gewicht. Lieferung vorerst nur in Österreich. |
| A-AUF-08 | Beim Löschantrag wandern auch die Adressen der Bestellungen in die gesperrte Zuordnung. Ohne Bestellung und Beleg wird nichts aufgehoben. |
| A-AUF-09 | Hat PPC eine Bestellung für eine Firma erfasst und ist deren Budget überschritten, gibt die Firma oder ein anderer PPC-Admin sie frei, nicht der Erfasser. |
| A-AUF-10 | „Anmelden für neue Benutzer“ heißt: Kunden legen neue Benutzer nur in den Zeiten der Erreichbarkeit an. Bestehende Benutzer melden sich jederzeit an und bestellen jederzeit. |
| A-AUF-11 | Die Höchstgrenzen gelten je Bestellung und brutto. Eine Vereinbarung gilt je Kunde bis zu einem Datum, nicht je Bestellung. |
| A-AUF-12 | Die 5.000 € ersetzen das frühere „ohne Limit“ bei Überweisung und Stripe. Die 1.000 € für Private mit Karte, Klarna oder PayPal bleiben. |
| A-AUF-13 | Ware ohne Gewicht und Maße ist nicht bestellbar, weil sich die Grenzen sonst nicht prüfen lassen. |
| A-AUF-14 | CRADiPa nennt kein Ablaufdatum. Ein Nachweis gilt daher 30 Tage ab der Prüfung und wird in den letzten 7 Tagen erneuert. |

## Noch offen

* **Begründung einer Ablehnung durch die Firma:** Sie gehört in die Mail an den Besteller und wird bis zum Mailversand nicht gespeichert.
* **Akten in CRADiPa:** Der Abgleich fragt vorhandene Akten ab. Das Anlegen einer Akte aus den Herstellerangaben braucht noch die Eingabemaske (AP-6). Bis dahin ist Ware ohne Akte nicht bestellbar.
* **Versand:** Das Versandmodul muss `versand_pruefen` bei Kommissionierung und Übergabe aufrufen.
* Eingabemasken für Gewicht und Maße, Erreichbarkeit, Höchstgrenzen und Vereinbarungen (AP-6).
* Lieferart, Lieferkosten und Liefertermin (K-12 bis K-15), Angebote, Aktionscodes und Gutscheine, Abos und Pakete, andere Länder und OSS.
* Mails und Auftragsbestätigung als PDF, Endpunkte der Admin-API (AP-6), Zahlungseingang und Mahnlauf mit automatischer Sperre (AP-7).
* Löschregister nach einer Wiederherstellung nachspielen (DSG-05) und im WORM-Speicher ablegen, inaktive Konten (DSG-03), lebenslange Kundenakte (DSG-04).
* Zeitplan für `bestellungen-ablaufen`, `nachweise-pruefen` und das tägliche Aufräumen von `kunde_gesperrt` auf dem Server. Bis dahin sind die Funktionen nur in Tests benutzt.

## Tests

`ci/db-test.sh` führt `kunde_db` und `auftrag_db` gegen PostgreSQL aus. Abgedeckt sind, jeweils ohne Mails und Webseiten: ZAH-14, ZAH-15, ZAH-24, KON-06, KON-11, KON-12, VK-01, VK-07 bis VK-10, VK-14, VK-22 bis VK-24, VK-26 bis VK-28, RF-01, RF-05, RF-06, RF-10 bis RF-12, RF-18, RF-21, PH-02, DSG-01 und DSG-07. Dazu kommen Tests für Höchstgrenzen, Erreichbarkeit, Preiswarnung und Nachweis; für sie gibt es in ShopPlan noch keine Szenarien.
