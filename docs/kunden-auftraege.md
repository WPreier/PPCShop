# Kunden und Aufträge auf Rechnung

Arbeitspaket AP-5, Datenmodell und Abläufe ohne Weboberfläche. Autor: Claude im Auftrag von Wolfgang Preier, 23.12.2026. Umgesetzt nach ShopPlan Kap. 20 (Kundenkonto), 35 SV-05 (Budgets und Freigaben), 39 (Datenklassen), 42 (Auftragsstatus), 47 A-05 bis A-08 (Kasse, Bestellung, Freigaben) und 53 Phase 1 (Direktkunden nur auf Rechnung).

| Baustein | Inhalt |
|---|---|
| `ppc-kunde` | Konto für Firma oder Privat, Benutzer mit Rolle, Freigaberecht und Budget, Adressen, Konditionen, Sperre, Löschantrag |
| `ppc-auftrag` | Kassenstand mit Prüfkette, Bestellung, Firmenfreigabe, PPC-Freigabe, Annahme, Rückzug, Storno, Fristen |
| Migration 0023 | Schemas `kunde`, `kunde_gesperrt` und `auftrag`, Tabelle `preis.kundenkondition`, Nummernkreis `BE` |
| `ppc-core bestellungen-ablaufen` (`expire-orders`) | beendet Bestellungen mit abgelaufener Freigabefrist, für einen Timer jede Minute |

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

1. **Kassenstand.** `kassenstand` prüft Konto, Rolle, Artikel, Menge, Verfügbarkeit, Adresse, Zahlart, Budget und Bestellgrenze. Er rechnet Preise und Steuer und bildet eine Prüfsumme über alles, was der Kunde sieht.
2. **Bestellbutton.** `bestellen` rechnet in derselben Transaktion neu. Stimmt die Prüfsumme nicht mehr, entsteht keine Bestellung, und der Kunde sieht den neuen Stand. Der gleiche Schlüssel ergibt immer nur eine Bestellung.
3. **Preis und Ware.** Der Preis ist ab dem Bestellbutton festgeschrieben (O-93). Positionen sind in der Datenbank unveränderlich. Eigener Bestand wird sofort reserviert, der Rest steht als „zu beschaffen“ in der Position.
4. **Freigaben.** Zuerst entscheidet die Firma, danach PPC. Ohne nötige Freigabe wird die Bestellung sofort angenommen, die Reservierung ist dann fest.

| Status | Bedeutung | Frist |
|---|---|---|
| `wartet_firma` | Budget reicht nicht, die Firma entscheidet | 14 Tage; nach 10 Tagen Hinweis unter „Offene Punkte“ |
| `wartet_ppc` | über der Bestellgrenze, PPC entscheidet (Admin-Stufe 2, offener Punkt „Bestellfreigabe“) | 2 Werktage; am letzten Werktag „dringend“ |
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

## Datenschutz (Kap. 39)

* Namen und Adressen stehen nur in `kunde.*`, `preis.kundenkondition`, `auftrag.angaben` und `kunde_gesperrt.zuordnung`. Journal, Bestellung und offene Punkte enthalten nur Nummern.
* Jede Tabelle nennt Datenklasse und Frist in ihrem Kommentar. Ein Test verlangt das für jede neue Tabelle dieser Schemas.
* **Löschantrag** (`loeschen`): Mit offenen Bestellungen wird nichts gelöscht, sondern gemeldet, was noch offen ist. Sonst sind Konto, Benutzer, Adressen und Konditionen sofort weg. Bestellungen und Belege bleiben ohne Namen.
* Die Zuordnung zur Person liegt danach gesperrt in `kunde_gesperrt`, sieben Jahre ab Jahresende, bei Lieferung in andere EU-Länder zehn Jahre. Der Shop kann sie nicht lesen, und die Datenbank verweigert das Löschen vor der Frist.
* Das Löschregister hält Nummer, Zeitpunkt, Umfang und Prüfsumme des Antrags fest.

## Auslegungen

Der Plan lässt diese Punkte offen. Wolfgang Preier hat sie noch nicht bestätigt.

| Nr. | Auslegung |
|---|---|
| A-AUF-01 | Bestellungen haben einen eigenen Nummernkreis `BE-JJJJ-NNNNNN`. `AU` gehört schon der Auftragsbestätigung. |
| A-AUF-02 | Das Monatsbudget zählt brutto alle Bestellungen des Kalendermonats, auch wartende, ohne abgelehnte und stornierte. |
| A-AUF-03 | Zur Bestellgrenze zählt der volle Betrag jeder angenommenen oder wartenden Bestellung, bis der Bankabgleich (AP-7) Zahlungen einträgt. |
| A-AUF-04 | Liegt ein Festpreis oder Rabatt unter dem Mindestaufschlag, gilt der Preis mit Mindestaufschlag. ShopLab sperrt den Artikel in diesem Fall. |
| A-AUF-05 | Die Steuer wird wie auf der Rechnung aus der Nettosumme je Steuersatz gerechnet, nicht je Stück. |
| A-AUF-06 | Werktage sind Montag bis Freitag ohne österreichische Feiertage. |
| A-AUF-07 | Höchstens 9.999 Stück je Artikel und 200 Positionen je Bestellung. Lieferung vorerst nur in Österreich. |
| A-AUF-08 | Beim Löschantrag wandern auch die Adressen der Bestellungen in die gesperrte Zuordnung. Ohne Bestellung und Beleg wird nichts aufgehoben. |
| A-AUF-09 | Hat PPC eine Bestellung für eine Firma erfasst und ist deren Budget überschritten, gibt die Firma oder ein anderer PPC-Admin sie frei, nicht der Erfasser. |

## Noch offen

* **Begründung einer Ablehnung durch die Firma:** Sie gehört in die Mail an den Besteller und wird bis zum Mailversand nicht gespeichert.
* **Nachweise je Position** (Vorgabe aus [abnahme.md](abnahme.md)): Preisversion, Menge, Lieferland, Kundenart und Steuersatz sind festgeschrieben. Artikelrevision, Bezugsquelle und die Prüfentscheidung aus CRADiPa fehlen, weil der Katalog diese Angaben noch nicht je Artikel führt. Ein abgelaufener Nachweis sperrt die Position daher noch nicht. **Das muss vor dem ersten echten Kundenauftrag dazukommen.**
* Lieferart, Lieferkosten und Liefertermin (K-12 bis K-15), Angebote, Aktionscodes und Gutscheine, Abos und Pakete, andere Länder und OSS.
* Mails und Auftragsbestätigung als PDF, Endpunkte der Admin-API (AP-6), Zahlungseingang und Mahnlauf mit automatischer Sperre (AP-7).
* Löschregister nach einer Wiederherstellung nachspielen (DSG-05) und im WORM-Speicher ablegen, inaktive Konten (DSG-03), lebenslange Kundenakte (DSG-04).
* Zeitplan für `bestellungen-ablaufen` und das tägliche Aufräumen von `kunde_gesperrt` auf dem Server. Bis dahin sind die Funktionen nur in Tests benutzt.

## Tests

`ci/db-test.sh` führt `kunde_db` und `auftrag_db` gegen PostgreSQL aus. Abgedeckt sind, jeweils ohne Mails und Webseiten: ZAH-14, ZAH-15, ZAH-24, KON-06, KON-11, KON-12, VK-01, VK-07 bis VK-10, VK-14, VK-22 bis VK-24, VK-26 bis VK-28, RF-01, RF-05, RF-06, RF-10 bis RF-12, RF-18, RF-21, PH-02, DSG-01 und DSG-07.
