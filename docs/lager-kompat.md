# Läger, Kompatibilität und offene Punkte (Version 0.6.0)

Modulwoche 4, zweiter Teil, nach ShopPlan Kap. 17. Umgesetzt nach:

* Kap. 05: Schemas `katalog`, `lager` und `aufgabe`.
* Kap. 07: Kompatibilitätsprüfung.
* Kap. 38: mehrere Läger.
* Kap. 47 G-04: jede Reservierung hat ein Ablaufdatum.
* Kap. 48 §2: Seite „Offene Punkte“.
* Kap. 48 §3: Lagerregel je Artikel, Verfügbarkeit K-07, Nachbestellvorschlag.

Auftrag: Wolfgang Preier, 10.12.2026, 23:38: „mach im Plan weiter“.

## Bausteine

| Crate | Inhalt |
|---|---|
| `ppc-kompat` | Merkmalsvorlagen je Kategorie (SV-11) und Regel-Engine, ohne Datenbank |
| `ppc-aufgabe` | Katalog der Typen offener Punkte (Kap. 48 §2.4) und die Abläufe dazu: melden, übernehmen, zurückstellen, abschließen, Ticket eintragen |
| `ppc-lager` | Lagerregel, Verfügbarkeit K-07, Nachbestellmenge (rein) und die Abläufe mit Datenbank (`db`) |
| `ppc-katalog` | neu `kompat` (Merkmale setzen, Warenkorb prüfen, passende Artikel), Art des Artikels, Veröffentlichung nur mit Lagerregel, offener Punkt „Preisfreigabe“ |
| `ppc-core` | neue Befehle `reservierungen-ablaufen`, `offene-punkte` und `aufgabentypen`; `preise-berechnen` frischt danach die Nachbestellvorschläge auf |

## Kompatibilitätsprüfung

Merkmale stehen je Artikel als `jsonb` in `katalog.artikel.merkmale`, mit GIN-Index für Filter. Sie werden vor dem Speichern gegen die Vorlage der Kategorie geprüft. Unbekannte Merkmale, falsche Typen und unerlaubte Werte werden abgewiesen.

Es gibt 14 Kategorien: CPU, Mainboard, Arbeitsspeicher, Gehäuse, Netzteil, Grafikkarte, SSD, Festplatte, Notebook, PC, Monitor, Dockingstation, Peripherie und Software.

| Regel | Teile | „passt nicht“, wenn |
|---|---|---|
| `sockel` | CPU, Mainboard | die Sockel verschieden sind |
| `speichertyp` | Arbeitsspeicher, Mainboard/Rechner | der Typ nicht unterstützt wird (KOM-01) |
| `speicherbauform` | Arbeitsspeicher, Mainboard/Rechner | DIMM und SO-DIMM gemischt werden |
| `speichertakt` | Arbeitsspeicher, Mainboard/Rechner | nie: Ein zu hoher Takt ergibt nur den Hinweis „läuft mit höchstens …“ |
| `speicherslots`, `speicher_max` | alle Module, Mainboard/Rechner | es mehr Module als Steckplätze oder mehr GB als erlaubt sind |
| `formfaktor` | Mainboard, Gehäuse | das Gehäuse den Formfaktor nicht aufnimmt |
| `gpu_laenge` | Grafikkarte, Gehäuse | die Karte länger als der Platz ist |
| `netzteil` | CPU und Grafikkarten, Netzteil | die Leistung unter Bedarf + 75 W Grundlast liegt. Unter +20 % Reserve: „passt“ mit Hinweis „reicht knapp“ |
| `laufwerke` | SSD/Festplatte, Gehäuse/Mainboard | es mehr Laufwerke 2,5″/3,5″/M.2 als Plätze gibt |
| `anschluss` | Peripherie/Dockingstation/Monitor, Rechner/Grafikkarte/Dockingstation | kein passender Anschluss da ist. Thunderbolt gilt auch als USB-C, eine neuere Thunderbolt-Version auch als ältere |
| `betriebssystem` | Software/Peripherie/Dockingstation, Rechner | das Betriebssystem nicht unterstützt wird |

Wie das Ergebnis entsteht:

* Jede Regel liefert „passt“, „passt nicht“ oder „unbekannt“ mit Begründung.
* Fehlt ein Merkmal, heißt das Ergebnis „unbekannt“, nie „passt“.
* Das Gesamtergebnis ist der schlechteste Befund.
* Ohne verbindende Regel gibt es keinen Befund. Eine Maus neben einem Toner warnt nicht.

Verwendung:

* Warenkorb und Paket-Editor zeigen nur „passt nicht“ als Warnung (`Bericht::warnungen`).
* Die Produktseite und der Zubehörvorschlag (KOM-02) bieten nur Artikel an, die **sicher** passen (`passt_sicher`, also mindestens eine Regel und alles „passt“).

**Auslegungen:**

* Die Regeln stehen im Code und nicht in der Datenbank (Regelwerk `kompat-1`). So sind sie getestet, versioniert und im Release signiert. Kap. 05 nennt Kompatibilitätsregeln im Schema `katalog`; dort liegen die Merkmale.
* Grundlast 75 W und Reserve 20 % beim Netzteil sind Annahmen. Bitte bestätigen oder ändern.

## Läger (Migration 0008)

| Tabelle | Inhalt |
|---|---|
| `lager.lager` | eigene Läger; `pilgersdorf` ist angelegt (SV-16). `verkauf = false` für ein reines Ersatzteil-Depot (Kap. 38) |
| `lager.lagerort` | Lagerorte je Lager |
| `lager.bestand` | Menge je Artikel und Lagerort; nie negativ, nie gelöscht |
| `lager.reservierung` | Reservierungen mit Ablauf (G-04) und feste Zuordnungen ohne Ablauf |
| `lager.umlagerung` | Umlagerung zwischen Lägern: unterwegs nicht verkaufbar (LAG-01) |
| `lager.artikel_lagerregel` | „Mindestlager“ (Mindestlagerstand ≥ 1, Zielbestand, Verpackungseinheit) oder „extern genügt“ |
| `einkauf.bestellung` | Lieferantenbestellungen aus dem Nachbestellvorschlag (Status „angelegt“; Versand folgt mit A-13) |

Ein Distributor ist **kein Lager**. Seine Meldungen in `einkauf.angebot` zählen nur als „lieferbar extern“.

Wie der freie Bestand entsteht:

* **Freier Bestand** = Bestand − aktive Reservierungen − feste Zuordnungen, über alle Verkaufsläger.
* Eine Bestandskorrektur unter die Reservierungen ist erlaubt, denn die Zählung gilt. Der freie Bestand bleibt dann 0.
* Jede Bestandsänderung eines Artikels läuft unter einer Transaktionssperre. So bekommen zwei Reservierungen nie dasselbe Stück.

Abläufe und Ereignisse:

| Ablauf | Funktion | Ereignis |
|---|---|---|
| Lagerregel setzen (Admin-Stufe 2) | `lagerregel_setzen` | ADMIN_AKTION + LAGERREGEL_GEAENDERT |
| Wareneingang, auch zu einer Bestellung | `wareneingang` | WARENEINGANG |
| Bestandskorrektur mit Grund (Stufe 2) | `bestand_korrigieren` | ADMIN_AKTION + BESTAND_KORRIGIERT |
| Umlagerung im Lager / zwischen Lägern | `umlagern`, `umlagerung_eingang` | UMLAGERUNG / UMLAGERUNG_START, UMLAGERUNG_EINGANG |
| Reservieren (Bestellbutton) | `reservieren` | RESERVIERUNG_ANGELEGT |
| Auftrag angenommen | `reservierung_fest` | RESERVIERUNG_FEST |
| Rückzug, Storno | `reservierung_freigeben` | RESERVIERUNG_FREIGEGEBEN |
| Fristenlauf (jede Minute) | `reservierungen_ablaufen` | RESERVIERUNG_FREIGEGEBEN |
| Nachbestellung bestätigen (Stufe 2) | `nachbestellung_bestaetigen` | ADMIN_AKTION + LIEFERANTENBESTELLUNG_ANGELEGT + AUFGABE_ABGESCHLOSSEN |

Reicht der freie Bestand für eine Reservierung nicht, meldet `reservieren` den Rest als „zu beschaffen“. Bei mehreren Verkaufslägern reserviert es zuerst im Lager mit dem meisten freien Bestand. Die Lagerwahl nach dem Weg zum Kunden kommt in Woche 20 (Kap. 38).

**Veröffentlichbar** ist Ware erst, wenn jedes aktive Verkaufslager eine Lagerregel hat. Dienstleistungen, Abos und Pakete brauchen keine (`katalog.artikel.art`).

### Verfügbarkeit (K-07)

| Lage | Anzeige |
|---|---|
| freier eigener Bestand > 0 | „Auf Lager (n Stück)“, über 10 „Auf Lager (mehr als 10)“ |
| eigener Bestand 0, ein zugelassener Lieferant mit Bestand > 0 und aktueller Meldung | „Lieferbar in x bis y Tagen“ |
| sonst | „Derzeit nicht bestellbar“ (RF-29) |
| gesperrt (z. B. O-94) | „Vorübergehend nicht bestellbar“ |
| nicht aktiv oder ohne Preis | nicht im Verkauf |

Welcher Lieferant zählt:

* „Aktuell“ heißt: nicht älter als das doppelte Feed-Intervall (IMP-03) und höchstens 48 h (A-25).
* Unter mehreren Lieferanten gilt die Reihenfolge der Lieferantenwahl, also die Kategorie vor der Lieferzeit.
* „keine_quelle“ ist keine Sperre. Mit eigenem Bestand bleibt der Artikel bestellbar.

**Auslegung:** Die Spanne y = x + 2 Tage gilt, bis die Lieferprognose kommt (Kap. 07, Woche 9).

### Mindestlager und Nachbestellvorschlag

Nach jeder Änderung prüft `mindestlager_pruefen` die Regel je Lager:

* Liegt der freie Bestand unter dem Mindestlagerstand, entsteht der offene Punkt „Mindestlager unterschritten“. Bei freiem Bestand 0 ist er „dringend“.
* Der Punkt enthält den Vorschlag: Menge = Ziel − frei − offen bestellt, aufgerundet auf die Verpackungseinheit. Der Lieferant kommt aus der Lieferantenwahl.
* Ist die Lage behoben, wird der Punkt „hinfällig“.

Was der Admin tun kann:

* bestätigen, auch mit anderer Menge oder anderem Lieferanten,
* das Mindestlager ändern,
* den Punkt bis zu einem Datum zurückstellen.

Eine automatische Nachbestellung gibt es nicht (O-101).

**Auslegung:** Der Punkt entsteht nur, wenn auch frei + offen bestellt unter dem Mindestlagerstand liegt. Sonst würde jede Reservierung einen schon bestellten Punkt wieder öffnen.

## Offene Punkte (Kap. 48 §2)

* Typen sind eine Aufzählung im Code. `ppc-core aufgabentypen` gibt die Tabelle für Plan und Hilfe aus.
* Nummer `OP-<Jahr>-<laufend>`. Je Typ und Bezug gibt es höchstens einen offenen Punkt (eindeutiger Index). Eine neue Meldung derselben Lage aktualisiert den Punkt.
* Status: offen, in Arbeit, zurückgestellt, erledigt, hinfällig. Journal: AUFGABE_ANGELEGT und AUFGABE_ABGESCHLOSSEN (mit Dauer und IT-Ticket-ID).
* Ticketsystem: Die Spalte `ticket_status` ist die Warteschlange (`ausstehend` → `angelegt` → `schliessen`). Die IT-Ticket-ID des Punkts steht bei jeder Admin-Aktion dazu. Der Client zum IT-Ticketsystem kommt mit der Admin-API.
* Angebunden sind bisher:
  * „Preisfreigabe“ (A-26): angelegt mit dem Vorschlag, erledigt durch Freigabe oder Verwerfen, hinfällig, wenn der Preis wieder in die Schutzregel fällt; nach Ablauf der Frist „dringend“.
  * „Mindestlager unterschritten“.

## Tests

* `ppc-kompat`: 9 Einheitentests, darunter KOM-01, Steckplätze, Sockel, unbekannt, Netzteil, Laufwerke, Anschlüsse, Betriebssystem, Vorlage.
* `ppc-lager`: 4 Einheitentests, darunter die K-07-Tabelle, RF-29, die 48-h-Grenze, Kategorie vor Lieferzeit und der Nachbestellvorschlag.
* `ppc-aufgabe`: 1 Einheitentest für den Katalog.
* Datenbanktests in `ppc-lager/tests/lager_db.rs`:
  * K-07 mit Reservierung, Fristenlauf, Mindestlager, Zurückstellen, IT-Ticket, Nachbestellung und Wareneingang zur Bestellung,
  * LAG-01 Umlagerung, Bestandskorrektur und Rechte,
  * Dienstleistung ohne Lagerregel.
* Datenbanktest in `ppc-katalog`: KOM-01/KOM-02 mit der Datenbank. Der Preisfreigabe-Test prüft zusätzlich die offenen Punkte.

## Noch offen

* Inventur je Lager mit Zählliste und INVENTUR_DIFFERENZ (LAG-03), Abwertung (LAG-04), Lagerwert je Ort (LAG-05): Woche 20.
* Lagerwahl nach dem Weg zum Kunden (LAG-02): Woche 20.
* Seriennummern beim Wareneingang und Kommissionierung/Entnahme: kommen mit Versand und Auftrag.
* Client zum IT-Ticketsystem (`POST /tickets`, `PATCH /tickets/{id}`): mit der Admin-API.
* Pakete erben die Verfügbarkeit ihrer Bestandteile: mit den Paketen (Woche 8).
* KI-Vorschläge zur Kompatibilität: später, als „KI-Vorschlag“ gekennzeichnet; die Regel-Engine entscheidet.
