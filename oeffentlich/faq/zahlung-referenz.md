# Zahlung: Belegnummer und Zahlungsreferenz

## F-ZA-01 Was ist die Zahlungsreferenz auf meiner Rechnung?

*Stand: 9.12.2026*

Jede Rechnung hat eine **Rechnungsnummer** wie `RE-2027-000001` und darunter eine **Zahlungsreferenz** aus 16 Ziffern, zum Beispiel:

**9382 6920 2700 0001**

Bitte geben Sie bei einer Überweisung genau diese Zahlungsreferenz als **Verwendungszweck** oder **Zahlungsreferenz** an. Die Leerzeichen dürfen Sie weglassen. Wenn Sie den QR-Code auf der Rechnung mit Ihrer Banking-App scannen, ist sie schon eingetragen.

Dieselbe Zahlungsreferenz sehen Sie auch auf Ihrem Kontoauszug bei einer SEPA-Lastschrift und auf Ihrer Kreditkartenabrechnung.

## F-ZA-02 Warum nur Ziffern?

*Stand: 9.12.2026*

Manche Banking-Apps und Kartenabrechnungen verändern Buchstaben und Bindestriche oder lassen sie weg. Ziffern kommen immer unverändert an. So können wir Ihre Zahlung sofort und ohne Rückfrage der richtigen Rechnung zuordnen.

## F-ZA-03 Wie ist die Zahlungsreferenz aufgebaut?

*Stand: 9.12.2026*

Die Zahlungsreferenz ist die Rechnungsnummer, nur in Ziffern geschrieben, mit einer **Prüfziffer** davor. Am Beispiel der Rechnung `RE-2027-000001`:

1. Die zwei Buchstaben werden durch ihre Nummer im Computer-Zeichensatz ASCII ersetzt: **R = 82**, **E = 69**.
2. Dahinter kommen das Jahr **2027** und die Nummer **000001**: `82692027000001`.
3. Für die Prüfziffer hängen wir zwei Nullen an (`8269202700000100`), teilen durch 97 und nehmen den Rest: **5**.
4. Die Prüfziffer ist 98 minus diesem Rest: 98 − 5 = **93**.
5. Die Prüfziffer kommt nach vorne: **9382692027000001**.

Die Buchstaben der anderen Belege: AN (Angebot) = 65 78, AU (Auftrag) = 65 85, GU (Gutschrift) = 71 85, LS (Lieferschein) = 76 83, MA (Mahnung) = 77 65.

## F-ZA-04 Wozu die Prüfziffer, und wie prüfe ich sie selbst?

*Stand: 9.12.2026*

Die Prüfziffer verrät Tippfehler. Es ist dasselbe Verfahren wie bei Ihrer IBAN: Eine falsche Ziffer oder zwei vertauschte Ziffern nebeneinander fallen immer auf.

Selbst prüfen: Stellen Sie die ersten zwei Ziffern ans Ende und teilen Sie die Zahl durch 97. Der Rest muss **1** sein.

`9382692027000001` → `8269202700000193` → geteilt durch 97 bleibt Rest **1**: richtig.

Mit einem Tippfehler, etwa `9382692027000002`, bleibt ein anderer Rest: falsch. Eine solche Zahlung ordnen wir nicht automatisch zu, sondern sehen sie uns von Hand an. Ihr Geld geht dabei nicht verloren, die Zuordnung dauert nur etwas länger.

## F-ZA-05 Ich habe die Zahlungsreferenz vergessen oder falsch eingegeben. Was nun?

*Stand: 9.12.2026*

Nichts weiter. Wir ordnen die Zahlung dann anhand von Betrag und Name zu und melden uns, falls etwas unklar ist. Bei mehreren offenen Rechnungen hilft es, wenn Sie uns kurz schreiben, welche Rechnungen Sie bezahlt haben.
