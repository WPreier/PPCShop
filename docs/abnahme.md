# Freigabe eines Geschäftsablaufs

Co-Autor: OpenAI Codex · 16.12.2026 · Dokumentationsnachtrag zum Code 0.8.1

Bezug [ShopPlan 51](https://github.com/WPreier/ShopPlan/blob/main/docs/51-abnahme.md) und [52](https://github.com/WPreier/ShopPlan/blob/main/docs/52-beratung-terminplan.md). Dies sind Abnahmeaufträge für die kommenden PRs. Bestehende Modulprüfungen allein schließen keinen Auftrag ab.

## Vor dem ersten Firmenauftrag

| Baustein im Repository | Was die KI im nächsten PR nachweisen soll | Menschliche Kontrolle |
|---|---|---|
| ppc-katalog, ppc-kompat, ppc-lager, ppc-cradipa | AP-5 bindet Revision, Bezugsquelle, Menge, Land und Prüfentscheidung. Letztes Stück in zwei Browsern und Sperre nach Angebot testen. | Auftrag und Ersatzangebot vergleichen, abgelaufenen Nachweis ablehnen. |
| ppc-aufgabe, Ticket-Client AP-4 | RF-30 und RF-33 mit fehlender Quittung und später Antwort. Ticketabschluss allein ändert keine Fachentscheidung. | Als Interessent Anfrage absenden, als Admin lösen, als Kunde Antwort abrufen. |
| ppc-admin, Migration 0010 | AP-6 prüft jede Fachoperation auf Stufe und Objektzugriff. Zugang mit TLS und Metadatenprüfung nachweisen. | Zweitgerät und Hardware-Schlüssel testen. Bei Stufe 4 vor und nach 24 Stunden prüfen. |
| ppc-docgen, Migration 0009 | AP-7 gleicht Zahlungsreferenz und Betrag mit Auftrag ab. Teilzahlung, zweiter Import und Korrektur testen. BEL-03 bis BEL-05 und echte Peppol-Zustellung getrennt verfolgen. | PDF, eingebettete Daten, Partnerquittung und BMD-Testimport derselben Rechnung vergleichen. |
| ppc-journal, ppc-verify, WORM | F3-Wiederaufbau auf getrenntem System mit gesperrtem Versand. Alte Rechnung und Löschregister nachprüfen. | Letzte wiederhergestellte Transaktion, Differenzliste und Zeit bis Freigabe dokumentieren. |

## Vertragslücke SD-06

Der [bisherige Vertrag](schnittstellen/cradipa.md) kennt im Entwurf final_report14d. Für P-01 gemeinsam mit CRADiPa einen versionierten Vertrag vereinbaren. Keine neuen Enum-Werte an den bisherigen Dienst senden. Bis zur Freigabe separaten manuellen Weg für schwere Vorfälle vorhalten.

* Fallart, Produktrevision, Kenntniszeit, Korrekturzeit, Meldungszeit, zuständige Rolle, Fristgrund und externe Quittung getrennt führen. Gleicher Ursprung kann zwei Verfahren erzeugen.
* Testuhr über Wochenende und Monatsende. Fehlende Korrekturzeit hält den Abschluss der Schwachstelle offen. Fehlende Vorfallmeldung löst Eskalation aus. Wiederholte Scans verschieben keine Frist.
* Der Test gegen den festgelegten CRADiPa-Stand prüft die technische Kommunikation. Einen tatsächlichen Eingang bei der Meldestelle kann nur deren Empfangsbeleg bestätigen.

## Vorlage für jede Freigabe

1. PR, Commit, Planversion, Akzeptanzkriterien und Szenario-IDs angeben. Im ShopPlan mit `node tests/protokoll.mjs P-02` eine leere Vorlage ausgeben. Je Rolle und Variante eine Kopie.
2. KI erstellt Tests, Gegenbeispiele und Rückfallanweisung. Wolfgang prüft vorab erwartete Beträge, Berechtigungen und Sperren unabhängig vom erzeugten Code. Bei Änderung an Datenformaten alte und neue Version zusammen testen.
3. Build und CI-Lauf verlinken. Staging über echte Bedienoberfläche durchlaufen. Welche Schritte waren simuliert, welche physisch ausgeführt, welche vom Partner bestätigt? Nur bereinigte Nachweisreferenzen eintragen.
4. Abbruchkriterien sind unter anderem eine doppelte Buchung, ungeklärte Differenz, falscher Mandant oder verlorene Erklärung. Funktion sperren, laufende Vorgänge sichern, Rückkehr zur kompatiblen Version oder Vorwärtskorrektur testen und betroffene IDs wiederholen.
5. Menschliche Entscheidung mit Zeitpunkt, Restpunkten und geprüfter Commit-ID festhalten. Änderungen nach Freigabe benötigen erneute Prüfung. Keine automatische Produktivsetzung durch KI.
