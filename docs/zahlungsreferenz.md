# Belegnummern und Zahlungsreferenz

Vorgabe: Wolfgang Preier, 9.12.2026. Umsetzung: `crates/ppc-beleg` (Rust), Migration 0004 (`beleg.zahlungsreferenz`, `beleg.aus_zahlungsreferenz`). Für Kunden erklärt: [FAQ F-ZA-01](../oeffentlich/faq/zahlung-referenz.md).

## Belegnummer

Format `<Kreis>-<Jahr>-<laufende Nummer>`, die Nummer immer 6-stellig: `RE-2027-000001`.

| Kreis | Beleg |
|---|---|
| AN | Angebot |
| AU | Auftrag |
| RE | Rechnung |
| GU | Gutschrift |
| LS | Lieferschein |
| MA | Mahnung |

Die Nummer läuft je Kreis und Kalenderjahr lückenlos von 000001 bis 999999. Vergeben wird sie in der Datenbanktransaktion des Belegs: Wird der Beleg nicht gespeichert, wird auch die Nummer nicht verbraucht. Bei mehr als 999999 Belegen in einem Kreis und Jahr lehnt die Datenbank ab, statt abzuschneiden. Kreise und Format sind endgültig mit der Steuerberatung abzustimmen.

## Zahlungsreferenz

Für den Verwendungszweck bei Überweisung, Kartenzahlung und SEPA-Lastschrift wird dieselbe Nummer **nur aus Ziffern** gebildet: Viele Banking-Apps, Kartenabrechnungen und Kassensysteme verlieren Buchstaben und Bindestriche oder ändern sie, Ziffern bleiben erhalten.

### Bildung

| Schritt | Regel | Beispiel `RE-2027-000001` |
|---|---|---|
| 1 | Jeden Kreisbuchstaben durch seinen dezimalen ASCII-Code ersetzen (A = 65 … Z = 90, immer zwei Ziffern) | R = 82, E = 69 → `8269` |
| 2 | Jahr (4 Ziffern) und Nummer (6 Ziffern) anhängen | `82692027000001` (14 Ziffern) |
| 3 | `00` anhängen und den Rest bei Division durch 97 bilden | `8269202700000100 mod 97 = 5` |
| 4 | Prüfziffer = 98 − Rest, immer zweistellig (02 bis 98) | `98 − 5 = 93` |
| 5 | Prüfziffer **vor** die 14 Ziffern stellen | `9382692027000001` (16 Ziffern) |

Zum Abtippen wird die Referenz in Vierergruppen gezeigt: `9382 6920 2700 0001`.

### Prüfung

Die ersten zwei Ziffern ans Ende stellen und durch 97 teilen. Der Rest muss **1** sein:
`8269202700000193 mod 97 = 1` → gültig.

Danach wird die Belegnummer zurückgewonnen: Ziffern 3–4 und 5–6 sind die ASCII-Codes der Kreisbuchstaben (65 bis 90), 7–10 das Jahr, 11–16 die Nummer.

### Warum MOD 97

Es ist dasselbe Verfahren wie bei der IBAN (ISO 7064, MOD 97-10, ISO 13616) und bei der internationalen Gläubigerreferenz RF (ISO 11649). Es erkennt sicher:

* jede einzelne falsche Ziffer,
* jeden Dreher zweier benachbarter Ziffern,

und die meisten anderen Fehler (die Wahrscheinlichkeit, dass ein zufälliger Fehler unerkannt bleibt, liegt bei etwa 1 zu 97). Der Test `jeder_einzelfehler_und_jeder_dreher_faellt_auf` in `ppc-beleg` prüft die ersten beiden Eigenschaften für alle Stellen.

### Wo die Referenz steht

| Zahlweg | Feld |
|---|---|
| Überweisung, EPC-QR-Code („Zahlen mit Code“) auf Rechnung und Kasse | Verwendungszweck (unstrukturiert, bis 140 Zeichen). Das strukturierte Feld des EPC-QR-Codes nimmt nur RF-Referenzen nach ISO 11649 an, deshalb wird es leer gelassen. |
| SEPA-Lastschrift (pain.008) | Verwendungszweck (`RmtInf/Ustrd`) und Ende-zu-Ende-Referenz (`EndToEndId`, bis 35 Zeichen) |
| Kartenzahlung | Zusatz in der Abrechnungsbezeichnung des Anbieters, z. B. `PPC 9382692027000001` (bei Stripe höchstens 22 Zeichen); außerdem in den Metadaten der Zahlung |

### Abgleich der Zahlungseingänge

`ppc-bank` sucht in camt.053/054 die Referenz in `EndToEndId`, im strukturierten und im unstrukturierten Verwendungszweck: 16 Ziffern am Stück oder in Vierergruppen (`Belegnummer::im_text_finden`). Nur Referenzen mit gültiger Prüfziffer zählen. Stimmt die Prüfziffer nicht (Tippfehler des Kunden), wird nichts automatisch zugeordnet; der Eingang geht als Vorschlag (Betrag und Name) an den Admin (ShopPlan Kap. 08).

### Gegenprobe

```sql
SELECT beleg.zahlungsreferenz('RE-2027-000001');        -- 9382692027000001
SELECT beleg.aus_zahlungsreferenz('9382 6920 2700 0001'); -- RE-2027-000001
SELECT beleg.aus_zahlungsreferenz('9382692027000002');    -- NULL (Prüfziffer falsch)
```

Der Test `zahlungsreferenz_sql_gleich_rust` prüft, dass die Datenbank und `ppc-beleg` dasselbe Ergebnis liefern.

<!-- Co-author: OpenAI Codex -->
