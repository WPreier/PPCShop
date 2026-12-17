# Abnahme eines Geschäftsablaufs

Erstfassung: OpenAI Codex, 16.12.2026 (zu 0.8.1). Überarbeitet: Claude, 16.12.2026 (0.8.3, 0.8.4), Google Antigravity (Gemini), 16.12.2026 (Plan 1.0.35), nach den Vorgaben von Wolfgang Preier vom 16.12.2026: **keine Prüfprotokolle von Hand, ein automatischer Test prüft alles selbst und meldet nur Abweichungen.**

Bezug: [ShopPlan 51](https://github.com/WPreier/ShopPlan/blob/main/docs/51-abnahme.md), [52](https://github.com/WPreier/ShopPlan/blob/main/docs/52-beratung-terminplan.md) (automatischer Gesamttest), [53](https://github.com/WPreier/ShopPlan/blob/main/docs/53-vertriebsphasen.md) (Vertriebsphasen) und [54](https://github.com/WPreier/ShopPlan/blob/main/docs/54-tiefenpruefung-benchmark-ki-plan.md) (Tiefenprüfung, Solo-AI-Review-Gate). Das sind Aufträge für die kommenden PRs. Bestehende Modultests allein schließen keinen Auftrag ab.

## Regel für jeden PR

1. Jede neue oder geänderte Funktion gehört zu Szenario-IDs aus `ShopPlan/tests/szenarien.md`. Die ID steht im Test (Kommentar oder Testname), z. B. `// Szenario PH-08`.
2. Der PR bringt die automatischen Tests für seine IDs mit: Erfolg, Abbruch, unberechtigte Rolle, Wiederholung, Ausfall und Wiederaufnahme. Fehlt ein Fall im Katalog, wird er vorher im ShopPlan ergänzt.
3. `node ../ShopPlan/tests/abdeckung.mjs . ../ShopTest --nur-fehlend` zeigt fehlende Testverweise. Den zweiten Pfad an den tatsächlichen Checkout anpassen. Nur der CI-Bericht je ID und Commit belegt den Testerfolg.
4. CI läuft grün. Der volle Gesamttest (ShopTest) läuft nachts und vor jeder Freigabe gegen Staging. Wolfgang bekommt nur bei Rot oder neuer Lücke einen Bericht (ID, Soll, Ist, Log, verursachender Commit).
5. **Zur Entscheidung (O-112)** stehen das zusätzliche unabhängige Modellreview, die OpenAPI-Clientgenerierung und der verkürzte Vorabtest aus Kapitel 54. Bestehende risikobasierte Tests und Wolfgangs Freigabe bleiben erforderlich. Mumo darf eingesetzt werden, sobald die App in Europa verfügbar und für den jeweiligen Einsatz erlaubt ist.
6. Menschlich bleiben nur echte Partnerproben mit Kleinbeträgen (T3) und die Freigabeentscheidung selbst. Keine automatische Produktivsetzung durch KI.

## Aufträge vor dem ersten Kundenauftrag (Phase 1)

[Kapitel 55](https://github.com/WPreier/ShopPlan/blob/main/docs/55-technik-phase-1.md) und [Kapitel 56](https://github.com/WPreier/ShopPlan/blob/main/docs/56-konsistenz.md) ergänzen AP-10 vor AP-5 und AP-6, AP-8 für DB-Grenzen, AP-9 für Feed-Alterung, AP-11 bis AP-14 für Warteschlange, [M-Con](schnittstellen/m-con.md), Peppol und Übernahme sowie AP-15 bis AP-18 für den Webweg. H1/H2 vor AP-18 abschließen.

| Baustein im Repository | Was der nächste PR automatisch nachweisen soll |
|---|---|
| ppc-katalog, ppc-kompat, ppc-lager, ppc-cradipa | AP-5 bindet je Auftragsposition Revision, Bezugsquelle, Menge, Land und Prüfentscheidung. Letztes Stück aus zwei Browserprofilen gleichzeitig: genau eine Reservierung. Abgelaufener Nachweis sperrt die Position. |
| ppc-aufgabe, Ticket-Client AP-4 | RF-30 und RF-33 mit fehlender Quittung und später Antwort; erneuter Versuch erzeugt kein zweites Ticket. KMBHelp meldet auch nach hinfaellig zunächst erledigt zurück. Entscheidungsgrund im Shop erhalten. Ticketabschluss allein ändert keine Fachentscheidung. Bei endgültigem Abschluss und weiter offener Aufgabe genau ein Folgeticket je Generation mit eigener shop_ref anlegen. |
| ppc-admin, Migration 0010 | AP-6 prüft jede Fachoperation auf Stufe und Objektzugriff, auch mit fremder Rolle. Zugang mit TLS und Metadatenprüfung. Stufe 4 vor und nach 24 Stunden mit Testuhr und virtuellem Zweitgerät. |
| ppc-docgen, Migration 0009 | AP-7 gleicht Zahlungsreferenz und Betrag mit dem Auftrag ab: Teilzahlung, zweiter Import desselben Auszugs, Korrektur. PDF, eingebettete Daten und BMD-Testimport derselben Rechnung werden maschinell verglichen. BEL-03 bis BEL-05 (Mails) und echte Peppol-Zustellung getrennt verfolgen. |
| ppc-journal, ppc-verify, WORM | F3-Wiederaufbau auf getrenntem System mit gesperrtem Versand; alte Rechnung und Löschregister werden automatisch nachgeprüft, Differenzliste als Bericht. |

## Zahlungen nach Vertriebsphase (ShopPlan 53)

Noch kein Zahlungscode im Repository. Für Modul 12a und 12b gilt: Phase 1 nur Rechnung, ohne jedes Zahlungs-Plugin lauffähig. Phase 2 Firmen mit Rechnung, Direktüberweisung, SEPA-Lastschrift und Kreditkarte über `pay-stripe` (ShopPlan 1.0.37, O-108: kein mPAY24). Phase 3 Private zusätzlich mit Direktüberweisung und SEPA-Lastschrift ohne Online-Limit sowie Karte, Klarna und PayPal über ein Plugin `pay-stripe` bis 1.000 € brutto je Bestellung. Tests PH-01 bis PH-18.

## Vertragslücke SD-06

Der [Vertrag mit CRADiPa](schnittstellen/cradipa.md) kennt nur `final_report14d` (Schwachstelle). Der Abschluss eines schweren Sicherheitsvorfalls (ein Monat nach Meldung) fehlt. Wolfgang Preier hat die CRA-Meldebereitschaft am 17.12.2026 als erledigt bestätigt. O-43, SD-06 und automatische Probe P-01 bleiben eigenständige Nachweise. Bis dahin keine neuen Enum-Werte an den bisherigen Dienst senden und den Vertrag gemeinsam mit CRADiPa versioniert erweitern.

Co-Autor: OpenAI Codex

Co-Autor: OpenAI Codex
