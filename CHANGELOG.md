# Änderungen

## 0.8.35 – 2026-12-24

Claude im Auftrag von Wolfgang Preier (Vorgaben vom 23.12.2026 zu den Auslegungen von AP-5). Beschreibung: [Kunden und Aufträge](docs/kunden-auftraege.md).

* Neu: Artikelrevision und Prüfentscheidung aus CRADiPa je Artikel und Land. Fehlt der Nachweis, ist er abgelaufen oder rot, ist die Position gesperrt. Jede Auftragsposition speichert Revision, Nachweis und Bezugsquelle.
* Neu: `ppc-core nachweise-pruefen` (`check-evidence`) für den täglichen Abgleich mit CRADiPa, mit offenen Punkten für gesperrte und bald ablaufende Artikel.
* Neu: Höchstgrenzen je Bestellung (2.000 € auf Rechnung, 5.000 € online, 0,5 m³, 250 kg), darüber nur nach Vereinbarung.
* Neu: Erreichbarkeit Montag bis Donnerstag 9:00 bis 17:00 Uhr ohne Feiertage in Österreich, Deutschland und Ungarn. Sie gilt für die Freigabefrist, neue Benutzer und den Versand.
* Neu: Liegt ein Kundenpreis unter dem Mindestaufschlag, entstehen eine Warnung und ein IT-Ticket. Die Administration zeigt alle offenen Punkte nach der Anmeldung.
* **Achtung:** Ware ohne Nachweis oder ohne Gewicht und Maße ist auf Rechnung nicht mehr bestellbar. Die ShopLab-Simulation ist davon nicht betroffen.
* Migration 0025 mit Rückwärtsskript, neues Schema `betrieb`. A-AUF-01 bis A-AUF-09, A-AUF-12 und TIC-01 bis TIC-03 sind bestätigt, A-AUF-10, A-AUF-11, A-AUF-13 und A-AUF-14 sind neu.
* Dienstdateien und `publish_catalog.py` rufen `admin-0835` und `core-0835` auf. Auf dem ShopLab-Server nicht eingespielt.
* Prüfung auf GitHub: ShopTest und CRADiPa sind privat. Die drei Jobs, die sie brauchen, lesen sie mit dem Repository-Geheimnis `QUELLEN_LESEN` (nur Leserecht).

## 0.8.34 – 2026-12-23

Claude im Auftrag von Wolfgang Preier (Vorgabe vom 9.12.2026, Arbeitspaket AP-4). Anbindung an das IT-Ticketsystem. Vertrag und Einrichtung: [Ticketsystem](docs/schnittstellen/ticketsystem.md).

* Neu: `ppc-core tickets-senden` legt zu jedem offenen Punkt ein IT-Ticket an und schließt es automatisch als erledigt, sobald im Shop entschieden ist.
* Wird ein Ticket ohne Entscheidung im Shop geschlossen, öffnet der Shop es wieder oder legt genau ein Folgeticket an.
* Eine verlorene Antwort erzeugt kein zweites Ticket. Bei Ausfall bleibt die Warteschlange stehen und wird nachgeholt.
* Neu: `ppc-core tickets-empfangen` nimmt signierte Rückmeldungen an, als eigener Prozess mit der Datenbankrolle `ppc_ticket`.
* Neu: `ppc-core ticketsystem-pruefen`. `ppc-core offene-punkte` zeigt IT-Ticket-ID, Link, Status, letzten Fehler und Rückfrage.
* Migration 0024 mit Rückwärtsskript.
* Dienstdateien und `publish_catalog.py` rufen `admin-0834` und `core-0834` auf.
* Geprüft gegen `ticket-sim` aus ShopTest 0.4.0 (`ci/ticket-test.sh`), noch nicht gegen das echte Ticketsystem. Auf dem ShopLab-Server nicht eingespielt.

## 0.8.33 – 2026-12-23

Claude im Auftrag von Wolfgang Preier. Kunden und Aufträge auf Rechnung (AP-5): Datenmodell und Abläufe ohne Weboberfläche ([Kunden und Aufträge](docs/kunden-auftraege.md)).

* Neu `ppc-kunde`: Konto für Firma oder Privat, Benutzer mit Rolle, Freigaberecht und Monatsbudget, Adressen, Kundenkonditionen, Sperre und Löschantrag nach Kap. 39.
* Neu `ppc-auftrag`: Kassenstand mit Prüfsumme, Bestellung mit festem Preis und Reservierung, Bestellgrenze 1.000 €, Freigabe durch Firma und PPC, Sofortannahme, Rückzug, Storno und Fristen.
* Migration 0023 mit den Schemas `kunde`, `kunde_gesperrt` und `auftrag`, Kundenkonditionen und dem Nummernkreis `BE`. Das Zurücknehmen ist gesperrt, sobald es Kunden oder Bestellungen gibt.
* Neuer Befehl `ppc-core bestellungen-ablaufen` (`expire-orders`).
* `ppc-lager`: Reservierungen eines Vorgangs lesen und verlängern.
* Dienstdateien und `publish_catalog.py` rufen jetzt `admin-0833` und `core-0833` auf. Auf dem Server ist diese Version noch nicht eingespielt.
* Die ShopLab-Simulation ist unverändert. Neun Auslegungen warten auf Bestätigung.

## Dokumentation zu 0.8.32 (23.12.2026)

Claude im Auftrag von Wolfgang Preier. Anleitung „Neue Version einspielen“ nach dem Einspielen von 0.8.32 auf dem ShopLab-Server berichtigt: Pfade zum Bauen, Datenbanksicherung im Skript, Programmname von `shoplab-admin`, Timer während des Tauschs. Kein neuer Programmstand.

## 0.8.32 – 2026-12-23

Claude im Auftrag von Wolfgang Preier. Dokumentation in Deutsch und Englisch, einheitliche Versionsnummer für den Server.

* Englische Dokumentation: README, Änderungsprotokoll und fast alle Dokumente neu übersetzt. Die bisherige maschinelle Übersetzung enthielt unlesbare Stellen und falsche Ereignisnamen, Befehle und Pfade.
* Neu: Anleitung „Neue Version einspielen“ für den ShopLab-Server ([ShopLab](docs/shoplab.md#neue-version-einspielen)) mit Dateiliste, Prüfung und Rückfall.
* Berichtigt: Das erste Admin-Konto entsteht mit `ppc-admin bootstrap`. Die Dokumentation nannte noch den alten Befehl `einrichten`.
* 15 unlesbare Kommentare im Programmcode berichtigt.
* Dienstdateien und `publish_catalog.py` rufen jetzt `admin-0832` und `core-0832` auf.
* Verhalten der Programme, Datenbank, Journal und Siegel sind unverändert.

## 0.8.31 – 2026-12-23

Claude im Auftrag von Wolfgang Preier. Alle Oberflächen gibt es jetzt in 31 europäischen Sprachen ([Sprachen](docs/sprachen.md)).

* Neu: Maltesisch, Luxemburgisch, Norwegisch, Isländisch, Albanisch, Bosnisch und Serbisch in lateinischer Schrift.
* Administration: vollständig in allen 31 Sprachen, bisher nur Deutsch und Englisch. Eine Auswahlliste ersetzt die Links, die geöffnete Ansicht bleibt beim Sprachwechsel erhalten.
* Siegel-Seite: jetzt auch in Irisch und Türkisch.
* Shop erkennt Browser mit Norwegisch (`no`, `nn`) und Montenegrinisch (`cnr`).
* Programme, Datenbank, Journal und Siegel sind unverändert. Fehlermeldungen des Servers bleiben Deutsch und Englisch.
* Die Übersetzungen stammen von einer KI und sind noch nicht von Muttersprachlern geprüft.

## 0.8.30 – 2026-12-23

Claude im Auftrag von Wolfgang Preier. Ordner und Dateien der Siegel heißen jetzt wie im Repository `ppcshop-seal`.

* Ordner `siegel/` → `seal/`, Dateien `siegel-NNNNNN.json` und `.tsr` → `seal-NNNNNN.json` und `.tsr`, Repository `ppcshop-siegel` → `ppcshop-seal`, Seite `/siegel/` → `/seal/`. Das gilt auch für die Objektnamen im WORM-Speicher ([SD-03](docs/schnittstellen/worm.md)).
* `ppc-ledger` und `ppc-verify` lesen nur noch die neuen Dateinamen. Es sind noch keine Siegel veröffentlicht, daher ist nichts umzubenennen.
* Der Klon auf dem Server liegt unter `/var/lib/ppcshop/seal`. Wer ihn schon unter `/var/lib/ppcshop/siegel` angelegt hat, verschiebt den Ordner, passt `PPC_SIEGEL_REPO` in `/etc/ppcshop/siegel.env` an und installiert `ppc-siegel.service` neu ([Betrieb](docs/betrieb-siegel.md)).
* Unverändert: Befehle, Skript- und Dienstnamen, Umgebungsvariablen, Ereignistypen, Journal, Hash-Vertrag und Siegelformat.

## 0.8.29 – 2026-12-23

Claude im Auftrag von Wolfgang Preier. Die Anwendung ist jetzt auch auf Englisch verfügbar und für 22 EU-Sprachen vorbereitet ([Sprachen](docs/sprachen.md)).

* Texte aller Oberflächen liegen im neuen Ordner `sprachen/`. `ci/sprachen.mjs` erzeugt daraus die Dateien für Shop, Administration und Siegel-Seite und prüft die Vollständigkeit.
* Shop: 24 Sprachen, Auswahl über `?lang=` oder die Browsersprache, ohne Speicherung im Browser. Fehlende Übersetzungen (Fehlermeldung beim Laden, Tastaturbelegung) ergänzt.
* Siegel-Seite in 22 Sprachen, eine Datei je Sprache.
* Administration: weitere Sprachen über eine Vorlage möglich, derzeit Deutsch und Englisch.
* Neue Crate `ppc-sprache`: Meldungen der Programme auf Englisch mit `PPC_LANG=en`. Die Admin-API liefert zusätzlich `error` und `hint`.
* Belege auf Englisch mit `"sprache": "en"`, Vorlage 3.
* Journal, Hash-Vertrag und Siegel bleiben unverändert.
* Behoben: Der Rauchtest in `ci/db-test.sh` rief noch `ppc-admin einrichten` auf, das es seit 0.8.13 nicht mehr gibt, und konnte zufällig abbrechen. GitHub führt diesen Teil nicht aus, deshalb war es nicht aufgefallen.
* Die Übersetzungen stammen von einer KI und sind noch nicht von Muttersprachlern geprüft.

## 0.8.28 – 2026-12-21

Co-author OpenAI Codex. ShopLab 0.8.28 verbindet Kundenpreise, Adressauswahl, Kreditrahmen und externen Testbestand mit Testbestellungen auf Rechnung. Eine Bestätigung und die letzten 50 Bestellungen sind pro Kontakt abrufbar. Nur österreichische Adressen, keine Fakturierung, Mail, Zahlung oder Auslieferung.

## 0.8.27 – 2026-12-21

Co-author OpenAI Codex. ShopLab benötigt SeDat 0.3.3 für die pfadabhängige PROXY-Einstellung. Das Portal nimmt gestreamte JSON-Anfragen an und hält die Grenze von 32 KiB auch ohne Content-Length ein.

## 0.8.26 – 2026-12-21

Co-author OpenAI Codex. ShopLab 0.8.26 ermöglicht persönliche Einladungen nach Rechnungsfreigabe. Der Administrator bestätigt Kontakt und Fassung mit Passkey. Die Kontaktperson richtet im Shop einen auffindbaren Passkey ein. Änderungen und Sperren beenden Sitzungen und offene Einladungen. Kundenpreise, Kreditprüfung und Bestellung auf Rechnung sind noch anzubinden.

## 0.8.25 – 2026-12-21

Co-author OpenAI Codex. Entscheidung Wolfgang Preier vom 21.12.2026. PPCShop startet ohne Altdaten. O-40 ist hier nicht anwendbar und keine Startbedingung. Für spätere Shops bleibt die Übernahme optional. ShopLab 0.8.25 erfasst Direktkunden manuell mit neuer Nummer, Kontakten, Adressen und Konditionen. Eine Testfreigabe für Rechnungskauf erfordert einen Passkey. Onlinezugang, Bestellprüfung und echte Fakturierung folgen separat.

## 0.8.24 – 2026-12-21

Co-author OpenAI Codex. ShopLab 0.8.24 erprobt AP-14 mit synthetischen Kunden, Adressen, offenen Posten und Vertragsständen. Der Probelauf zeigt Feldzuordnungen und Salden. Stufe 3 bestätigt das geprüfte Paket per Passkey. Wiederholungen erzeugen keine zweite Übernahme. O-40, Echtdaten, Einzelpreise, Einladungen und Rechnungskauf bleiben offen.

## 0.8.23 – 2026-12-21

Co-author OpenAI Codex. ShopLab 0.8.23 ordnet Artikel nach Hersteller, Lieferant, Herstellerartikelnummer und optionaler Charge eindeutig zu. Gruppen vererben öffentliche Merkmale über den Hauptpfad und unterstützen automatische Zuordnungen. Die Admin-Anmeldung bietet optional ein Cookie für den eigenen PC mit zwei Stunden Leerlauf und zwölf Stunden Höchstdauer.

## 0.8.22 – 2026-12-21

Co-author OpenAI Codex. PPCShop 0.8.22 führt ein zentrales Nummernregister für Lieferanten, Hersteller, Warengruppen, Artikel und Kundenreferenzen ein. Eine Hauptgruppe bestimmt die Kalkulation. Weitere Zuordnungen und mehrere Eltern ermöglichen alternative Navigationswege ohne Artikelkopien. AP-14 ergänzt später die Kundendaten.

## 0.8.21 – 2026-12-21

Co-author OpenAI Codex. Artikel lädt die Liste direkt und zeigt einen leeren Bestand ausdrücklich an. In der Artikelpflege erzeugt der Name automatisch eine editierbare ID. Asus wird zu `asus`, Mini-PC zu `mini-pc` und haym.infotec zu `haym-infotec`. Der Anzeigename bleibt unverändert. Herstellerland als zweistelligen Ländercode angeben. Die Begründung ist vorbelegt. Nach dem Speichern Bestätigung und Zähler prüfen. Bei gleicher ID erscheint eine Meldung am Formular. Fehlende Stammdaten werden zuerst angeboten. Ein Stammdatensatz allein erzeugt noch keinen Artikel.

## 0.8.20 – 2026-12-21

Co-author OpenAI Codex. ShopLab 0.8.20 ergänzt die Artikelpflege mit Stammdaten, CSV-Zuordnung, Preisberechnung, Versionsverlauf und Passkey-Freigabe. Nur freigegebene Artikel erscheinen im Testshop. AP-14 folgt mit Bestandskunden und Rechnungskauf. O-24 bleibt offen.

## 0.8.19 – 2026-12-21

Co-author OpenAI Codex. ShopLab-Vorlageneditor, Passkey-Freigabe, Versionsverlauf, Wiederherstellung, Druckliste und Statusüberwachung.

## 0.8.18 – 2026-12-21

Co-author OpenAI Codex. Browsersitzung beim Neuladen, Belegvorlage 2, Inlandszahlungen und korrigierte Shopdomain.

## 0.8.17 – 2026-12-21

Co-author OpenAI Codex. AP-12 · Geprüfte PDF-Vorschau, Download und zweisprachige Musterbestätigung für den Rücktritt.

## 0.8.16 – 2026-12-21

Co-author OpenAI Codex. AP-12 · Isolierter Mailpit-Test mit drei PDF-Mustern und Prüfung der Rohmail.

## 0.8.15 – 2026-12-21

Co-author OpenAI Codex. AP-12 · Mailtest ohne Zustellung · M-Con HMAC v2 · HTTP 202/200 · SHA-256.

## 0.8.14 – 2026-12-21

Co-Autor OpenAI Codex. AP-11 mit transaktionaler Warteschlange, Wiederanlauf, lokalem Testempfänger, Statusfiltern und protokollierter Wiederfreigabe.

## 0.8.13 – 2026-12-20

Co-Autor OpenAI Codex. Interaktive Administration per SSH oder vor Ort, PPC-Kunde 02 und SMTP-Lebenszeichen.

## 0.8.12 (20.12.2026) · Konsolenprüfung

Co-Autor OpenAI Codex. Zusätzliche Konsolenprüfung vor Kontoänderungen, englisches Betriebshandbuch und Prüfung auf fehlende Sprachfassungen.

## 0.8.11 (20.12.2026) · Lokale Konsole

Co-Autor OpenAI Codex. Migration 0011, Kontenverwaltung, Sperren und Benachrichtigungen. Admin DE/EN, Shop mit 24 Sprachen, hell und dunkel. Englische Dokumentation als maschineller Entwurf.

## 0.8.10 (20.12.2026) · Konten und Passkeys

Co-Autor: OpenAI Codex. Interne Kontenübersicht, Anträge, Bestätigungslink, Abbruch und Ausführung. Stufe 4 bleibt verbindlich.

## 0.8.9 (20.12.2026) · Interne Administration

Co-Autor: OpenAI Codex. Passkey-Registrierung und Anmeldung, Artikelliste und einzelne CSV-Entwürfe mit Vorschau. Die Admin-Oberfläche bleibt vom öffentlichen Shop getrennt.

## 0.8.8 (20.12.2026) · Shoplab

Co-Autor: OpenAI Codex. Statischer Testkatalog, Warenkorb, Rechnungsvorschau, mobile und Desktop-Browserprobe, TLS-Betrieb und M-Con-Test mit Signaturversion 2. Keine echte Bestellung. Siehe [Betrieb](docs/shoplab.md).

## 0.8.7 (17.12.2026) · PPC-Seals

Co-Autor: OpenAI Codex. Interne Schnittstelle SD-10 und isolierter Vertragstest. Kein Echtversand. Mumo bei Verfügbarkeit und zulässigem EU-Einsatz möglich.

## 0.8.6 (17.12.2026) · AP-10 und CSV-Muster

Co-Autor: OpenAI Codex. Asynchrone Übergabe an festen Kernpool, Fristen für PostgreSQL und HTTP, Tests für Überlast und Wiederanlauf. CSV-Vorlagen für die Feldzuordnung. Kein Produktivnachweis. Details in docs/ap10.md.

## 0.8.5 (16.12.2026) · Konsistenzprüfung mit ShopPlan 1.0.37

Co-Autor: OpenAI Codex. Dokumentationsstand c37ebfa zu 1.0.35 nachgetragen. Vertrag IF-11, Freigabestatus, Testverweise und Phasenabnahme aktualisiert. Keine Änderung der Rust-Logik.

## 0.8.4 (16.12.2026): Doku nach ShopPlan 1.0.34

Wer: Claude im Auftrag von Wolfgang Preier (Entscheidung O-108 per Karte, 16.12.2026, 17:40: auch Firmen-Kreditkarten über Stripe). Was: nur `docs/abnahme.md`, README, `docs/stufe-0.md` und Versionsnummer; kein Programmcode. Phase 2 nutzt `pay-stripe` statt `pay-mpay24`.

## 0.8.3 (16.12.2026): Doku nach ShopPlan 1.0.33

Wer: Claude im Auftrag von Wolfgang Preier (Antworten vom 16.12.2026 auf die Prüfung der Codex-Überarbeitung: „alles in main mergen“). Was: nur Doku und Versionsnummer, kein Programmcode.

* `docs/abnahme.md` umgestellt: keine Prüfprotokolle von Hand, jede Szenario-ID bekommt einen automatischen Test, Abdeckungsbericht über `ShopPlan/tests/abdeckung.mjs`, Bericht an Wolfgang nur bei Abweichung. Zahlungen nach Vertriebsphase (ShopPlan 53, Stand 1.0.33). SD-06: Meldeweg bis 11.12.2027.
* README und `docs/stufe-0.md`: Version 0.8.3 und Bezug ShopPlan 1.0.33 (vorher stand nach dem Zusammenführen von PR 17 und 18 noch 0.8.1 bzw. Plan 1.0.20).
* Der Eintrag „Dokumentation zu 0.8.1“ (PR 18, Codex) hatte keine eigene Version; er ist in 0.8.3 aufgegangen und steht unten an seinem zeitlichen Platz.

## 0.8.2 (16.12.2026): CI-Job Belege robust

Wer: Claude (Fehlerbehebung nach rotem CI-Job auf main d85b878; Regel von Wolfgang Preier: Fehler in allen Repos melden und beheben). Was: nur `ci/belege-pruefen.sh`, kein Programmcode.

* Maven ruft `maven-dependency-plugin` jetzt voll angegeben in der bewährten Fassung 3.8.1 auf statt über das Kürzel `dependency:`. Ursache des Fehlers: Das Kürzel löst Maven zur neuesten Fassung 3.11.0 auf, deren JAR `repo.maven.apache.org` den GitHub-Läufern nicht auslieferte (404), obwohl die Metadaten sie schon nennen. In der CI schlug das dreimal fehl („No plugin found for prefix 'dependency'“), ein erster Versuch mit fest 3.11.0 ebenso. Eigentliche Ursache laut drittem CI-Lauf: `repo.maven.apache.org` drosselt die GitHub-Läufer (HTTP 429). Deshalb lädt das Skript jetzt über den öffentlichen Google-Spiegel von Maven Central (`ci/belege/settings.xml`) mit strenger Prüfsummenprüfung (`-C`). Dazu bis zu drei Versuche, ab dem zweiten mit `-U`.
* Der Zwischenspeicher der Prüfwerkzeuge gilt jetzt nach Prüfsumme der `pom.xml` statt nach Dateizeit. Bisher war die `pom.xml` nach jedem frischen Checkout neuer als der Cache, der Cache in der CI also wirkungslos.
## Dokumentation zu 0.8.1 (16.12.2026)

Co-Autor: OpenAI Codex. Standübersicht aktualisiert und Abnahmeaufträge mit ShopPlan 1.0.31 verknüpft. Kein neuer Binärstand.

## 0.8.1 (16.12.2026): Auslegungen bestätigt

Wer: Claude im Auftrag von Wolfgang Preier (Bestätigung 16.12.2026, 00:52: alle zehn Auslegungen der Belege und A-ADM-01 bis A-ADM-07 „ok“, „Plan bitte nachziehen, alles dokumentieren“). Was: nur Doku, kein Code geändert.

* `docs/belege.md`: Auslegungen 1 bis 10 als bestätigt gekennzeichnet (Gestaltung mit Wortmarke, Farbe und Schrift; eigene Ereignistypen; Zahlungsreferenz auf jedem Beleg; UID-Grenze; Mahnstufen; Peppol; BEL-03 bis BEL-05; Rust 1.92; Beispieldaten; quick-xml-Bewertung).
* `docs/admin-api.md`: Auslegungen A-ADM-01 bis A-ADM-07 als bestätigt gekennzeichnet.
* `docs/belege.md`, Tests: Zuordnung der Szenarien berichtigt. ShopPlan legt BEL-03 bis BEL-05 schon als Mail-Szenarien fest; sie bleiben offen bis zum Mailversand, BEL-07/08 (Peppol über ecosio) sind nur als Vorstufe (UBL erzeugt und geprüft) gebaut. Auslegung 7 entsprechend berichtigt.
* `docs/stufe-0.md`: Modulwoche 3 (Belege) als gebaut in 0.8.0 eingetragen, Bestätigungen vermerkt.

## 0.8.0 (15.12.2026): AP-2 Belege

Wer: Claude im Auftrag von Wolfgang Preier (Freigabe der Arbeitspakete AP-0 bis AP-9, 11.12.2026 23:07; Merge freigegeben 15.12.2026 23:33). Was: Arbeitspaket AP-2, Modulwoche 3 Belege (ShopPlan Kap. 08, 12, 17, 40; BEL-01 bis BEL-07).

* Neues Crate `ppc-docgen`: Belegmodell `beleg/1` (Cent, Tausendstel, keine Gleitkommazahlen), Rechnung mit Steuer je Kategorie und Satz, Pflichtangaben nach § 11 UStG, E-Rechnung ebInterface 6.1 und Factur-X (CII D16B, EN 16931) eingebettet in PDF/A-3b, Peppol BIS Billing 3.0 (UBL 2.1) getrennt, EPC-QR-Code mit der Zahlungsreferenz, Typst-Vorlage für Rechnung, Gutschrift, Lieferschein, Auftragsbestätigung, Mahnung und Angebot; gleiche Daten ergeben dasselbe PDF Byte für Byte; Ablage mit Nummer aus `ppc-beleg`, Hash ins Journal und WORM-Archiv.
* Migration 0009: Tabellen `beleg.beleg`, `beleg.datei`, `beleg.archiv`, unveränderlich (kein UPDATE, DELETE, TRUNCATE), Prüfung von Hash, Zahlungsreferenz und Summen in der Datenbank; Ereignistypen LIEFERSCHEIN_ERSTELLT und AUFTRAGSBESTAETIGUNG_ERSTELLT.
* `ppc-core beleg-erzeugen` und `belege-archivieren`.
* `ci/belege-pruefen.sh` und CI-Job `belege`: veraPDF (PDF/A-3b), XML-Schema ebInterface/CII/UBL, Schematron EN 16931 und Peppol mit Gegentest; Rauchtest gegen den WORM-Simulator erweitert.
* Tests: 11 ohne und 5 mit Datenbank (u. a. 50 parallele Rechnungen lückenlos).
* Doku `docs/belege.md` mit zehn Auslegungen (u. a. Gestaltung ohne Logo, Farbe, Schrift).
* Neue Abhängigkeiten: Typst 0.15.1 (Apache-2.0, braucht Rust 1.92 für dieses Crate), qrcodegen 1.8 (MIT), Schrift Source Sans 3 (OFL 1.1); nur für Tests lopdf 0.48 und roxmltree. Zwei Meldungen zu quick-xml über Typst bewertet: nicht betroffen.
## 0.7.0 (15.12.2026): AP-3 Admin-API Kern

Wer: Claude im Auftrag von Wolfgang Preier (Freigabe der Arbeitspakete AP-0 bis AP-9 am 11.12.2026, 23:07; WebAuthn-Grundlage „Eigene Prüfung auf aws-lc-rs“ am 11.12.2026, 23:21). Wann: 11./12.12.2026, Merge freigegeben von Wolfgang am 15.12.2026, 22:33. Was: Modulwoche 5, Teil a (ShopPlan Kap. 13, 14, 41 §4 / O-82, 48 §2.3, O-30).

* Neues Crate und Programm `ppc-admin`: Anmeldung mit Passkey (WebAuthn Level 3, ES256/EdDSA/RS256, UV Pflicht, Zählerprüfung), eigene schmale Prüfung auf AWS-LC mit strengem CBOR-Leser; Sitzungen (Leerlauf 30 min, höchstens 12 h, Token nur als SHA-256 gespeichert); vier Admin-Stufen mit höchster Stufe je Konto; Stufe 3 mit Einzelbestätigung (an Pfad und Körper gebunden) oder Freigabesitzung 15 min; Stufe 4 als Vorgang mit Anzeige am zweiten Gerät, Hardware-Schlüssel und 24 h Wartezeit; nur Büronetz; Maschinenzugriff mit Protokoll v1 (`PPC-ADMIN-v1`) nur lesend; Sperre nach 5 Fehlversuchen; jede schreibende Aktion als ADMIN_AKTION mit Grund und IT-Ticket-ID.
* Erstzugang `ppc-admin einrichten <konto> <name>` über die Server-Konsole, nur solange kein gültiger Passkey existiert.
* Migration 0010 (reserviert für AP-3): Schema `admin` (Konten, Passkeys, Einrichtungscodes, Sitzungen, Challenges, Vorgänge, Mitteilungen, Anmeldeprotokoll), Ereignistyp `ADMIN_PASSKEY_REGISTRIERT`, Bestätigung `server_konsole` in `journal.admin_aktion` nur für `admin.einrichten`; kein DELETE; Rückbau nur ohne Konten. 0009 bleibt für AP-2 frei.
* `ppc-db`: `Bestaetigung::ServerKonsole`.
* Tests: 11 Einheitentests (CBOR nach RFC 8949, base64url, WebAuthn, Netze, Stufen, Zufallseingaben), Datenbanktest ADM-01 mit Software-Authenticator, Rechte von `ppc_verify`; Rauchtest `ppc-admin einrichten`; bestehende Rückbau-Tests um 0010 ergänzt.
* Doku `docs/admin-api.md` mit OpenAPI und sieben Auslegungen A-ADM-01 bis A-ADM-07 zur Bestätigung (u. a. keine MDS3-Prüfung der Attestierung, TLS vor dem Dienst noch offen).
* Keine neuen externen Abhängigkeiten (`cargo deny` grün).

## 0.6.0 (11.12.2026)

Wer: Claude im Auftrag von Wolfgang Preier („mach im Plan weiter“, 10.12.2026 23:38). Was: Modulwoche 4 zweiter Teil: Kompatibilitätsprüfung, Läger, offene Punkte (ShopPlan Kap. 05, 07, 38, 47 G-04, 48 §2 und §3).

* Neues Crate `ppc-kompat` (ohne Datenbank): Merkmalsvorlagen für 14 Kategorien (SV-11) und Regel-Engine mit „passt“, „passt nicht“ oder „unbekannt“ samt Begründung: Sockel, Speichertyp, -bauform, -takt, Steckplätze, Höchstspeicher, Formfaktor, Grafikkartenlänge, Netzteilleistung (75 W Grundlast, 20 % Reserve), Laufwerksschächte, Anschlüsse (Thunderbolt ⊇ USB-C), Betriebssystem. KOM-01 und KOM-02.
* Neues Crate `ppc-aufgabe`: Seite „Offene Punkte“ (Kap. 48 §2) mit dem Typenkatalog als Aufzählung, Nummern `OP-<Jahr>-<laufend>`, höchstens einem offenen Punkt je Typ und Bezug, Zurückstellen, Abschluss mit Dauer und IT-Ticket-ID, Warteschlange zum Ticketsystem.
* Neues Crate `ppc-lager`: Lagerregel je Artikel und Lager (Mindestlager oder „extern genügt“), Verfügbarkeit K-07, Lagerorte, Bestand, Wareneingang (auch zu einer Bestellung), Bestandskorrektur und Lagerregel als Admin-Aktion Stufe 2, Umlagerung mit Transit (LAG-01), Reservierungen mit Ablauf und feste Zuordnungen (G-04), Fristenlauf, offener Punkt „Mindestlager unterschritten“ mit Nachbestellvorschlag, Bestätigung legt eine Lieferantenbestellung an (keine automatische Nachbestellung, O-101).
* `ppc-katalog`: Art des Artikels (Ware, Dienstleistung, Abo, Paket), Kategorie und Merkmale (`kompat`), Ware nur mit Lagerregel für jedes Verkaufslager veröffentlichbar (Kap. 48 §3.1), offener Punkt „Preisfreigabe“ zu jedem Preisvorschlag (A-26) samt IT-Ticket-ID bei der Freigabe.
* Migration 0008: Schemas `lager` und `aufgabe`, Tabelle `einkauf.bestellung`, Spalten `art`, `kategorie`, `merkmale` (GIN-Index) in `katalog.artikel`, Lager `pilgersdorf`; 4 neue Ereignistypen; kein DELETE; Rückbau nur ohne Lager-, Merkmals- und Aufgabendaten.
* `ppc-core reservierungen-ablaufen`, `offene-punkte`, `aufgabentypen`; `preise-berechnen` frischt danach die Nachbestellvorschläge auf.
* Tests: 14 neue Einheitentests, 4 neue Datenbanktests (K-07, RF-29, G-04, LAG-01, KOM-01/02, Mindestlager, Nachbestellung, Rechte), Preisfreigabe-Test prüft die offenen Punkte; Rauchtest erweitert.
* Doku `docs/lager-kompat.md` mit Auslegungen (Netzteil-Reserve, Lieferspanne, Mindestlager-Punkt erst, wenn nicht schon bestellt).
* Keine neuen externen Abhängigkeiten; Sicherheitsbericht GRÜN.

## 0.5.1 (10.12.2026)

Wer: Claude im Auftrag von Wolfgang Preier (Entscheidung 10.12.2026, 22:21: „Die Rundung ist ok. Preissprung max. 20 % sonst muss eine manuelle Freigabe erfolgen.“). Was: Schutzregel.

* `ppc_preis::schutz::Schwellen::default().sprung` von 30 % auf 20 %: Ein Preis, der mehr als 20 % vom aktuellen Preis abweicht (nach oben oder unten), wird nie automatisch veröffentlicht, sondern immer als Vorschlag mit dem Grund „Preissprung“ zur Freigabe vorgelegt.
* Neuer Test `sprungschwelle_20_prozent` (genau 20 % kein Sprung, +25 % und −21 % Sprung).
* Doku `docs/katalog-preis.md`: Sprungschwelle 20 %; Rundung `…,90` für Zubehör bestätigt (eigene Artikelgruppe mit `komma90`).

## 0.5.0 (10.12.2026)

Wer: Claude im Auftrag von Wolfgang Preier („Ja bitte fang an“, 10.12.2026 21:54, mit Katalog und Preisen). Was: Modulwoche 4 Katalog und Preise (ShopPlan Kap. 07, 35 SV-09, 47 A-25/A-26, 48 §4), Mengengerüst 1000 Artikel mit je bis zu 10 Bildern und einer 3D-Ansicht, bis 10 Preisupdates je Tag.

* Neues Crate `ppc-preis` (ohne Datenbank, ganzzahlig): Kalkulation effektiver EK → Gestehungspreis → Listenpreis mit Aufschlag, Produkt- und Gruppenrabatt, Mindestaufschlag und Rundung (`…9,90`, `…,90` oder Cent je Gruppe); Endpreis an der Kasse in fester Reihenfolge (Staffel ab 11 Stück, höchster Kundenrabatt, Aktion, Mindestaufschlag, Zahlart; kein Zahlart-Aufschlag); 30-Tage-Tiefstpreis (§ 9a PrAG); Schutzregel ±5 % gegen den Referenzpreis mit Sprungschwelle 30 %; O-94 nach 24 h; Lieferantenwahl nach Kategorie, Termin und Preis (O-99).
* Neues Crate `ppc-katalog`: Artikel, Hersteller (GPSR Art. 19, Akteur für CRADiPa über `ppc-cradipa`), Gruppen; Medien mit Formaterkennung aus den Bytes (AVIF, WebP, JPEG, PNG, GLB 2.0), inhaltsadressiert; Preislisten als CSV mit Format je Lieferant und Plausibilitätsprüfung (ganzer Lauf verworfen bei Fehlern oder deutlich kleinerer Datei); Preisläufe mit Veröffentlichung oder Vorschlag; Freigabe und Verwerfen nur mit Admin-Stufe 3 und IT-Ticket; Programm `ppc-feed`.
* Migration 0007: Schemas `katalog`, `einkauf`, `preis`; neue Rolle `ppc_feed` (nur Staging); 8 neue Ereignistypen (`nur_information`); Grenzen für Bilder, 3D-Ansicht und Staffel in der Datenbank; `NOTIFY ppc_preis` bei jeder Preisänderung; Rückbau nur ohne Katalog- und Preisereignisse.
* `ppc-core preise-berechnen <lieferant>` und `ppc-core preisfristen`.
* Tests: 29 neue Einheitentests, 7 Datenbanktests (IMP-01 bis IMP-03, PRE-01, A-25, A-26, O-94, Rollen, Medien, Mengengerüst 1000 × 10 mit Kettenprüfung), Rauchtest um `ppc-feed` erweitert.
* Doku `docs/katalog-preis.md` mit Auslegungen (IMP-02, PRE-01, Sprungschwelle) und dem, was in Woche 4 noch offen ist.
* Neue Abhängigkeit `csv` 1.4 (BurntSushi, MIT/Unlicense); Sicherheitsbericht GRÜN.

## 0.4.1 (10.12.2026)

Wer: Claude im Auftrag von Wolfgang Preier („mach bitte weiter“, 10.12.2026 02:30). Was: SD-08 Weg 1, jeder CRADiPa-Nachweis kommt ins Journal und damit ins Tagessiegel (ShopPlan Kap. 50 §7 Schritt 4).

* Migration 0006: Ereignistypen `COMPLIANCE_GEPRUEFT`, `VERPACKUNG_BEWERTET`, `EPR_GEBUCHT`, `EPR_MONATSBELEG`, `MELDUNG_ENTWURF`, `MELDUNG_ABGESCHICKT`, `NACHWEIS_ERFASST`, alle `nur_information`; Rückbau nur ohne solche Ereignisse.
* `ppc_cradipa::journal`: Buchungsanträge mit kanonischer Nutzlast ohne Gleitkomma, Nachweis-Hashes in `doc_sha256`, `event_id` als UUID v5 (gleicher Nachweis = kein zweites Ereignis).
* Datenbanktest bucht ein echtes `COMPLIANCE_GEPRUEFT` als `ppc_core` und prüft Wiederholung und Rückbau-Sperre.
* Vertrag `docs/schnittstellen/cradipa.md` Fassung 2 (§7 Tabelle der Ereignisse).

## 0.4.0 (10.12.2026)

Wer: Claude im Auftrag von Wolfgang Preier (Auftrag 10.12.2026, 01:34: CRADiPa per Schnittstelle einbauen, keine Doppelentwicklung; Entscheidungen O-104 bis O-106, Freigabe 02:00). Was: Anbindung von CRADiPa (ShopPlan Kap. 50).

* Neues Crate `ppc-cradipa`: Datenumschlag CCE v0.1 (verlustfrei gegen die 5 Referenzvektoren von CRADiPa), Abbildung Shop-Artikel → CCE, CCE-Hash v1 für Journal und Siegel, Client für `cradipa-edge` mit HMAC v1 (SD-04 Produktdaten und Ampel, SD-05 PPWR und EPR, SD-06 Monitoring und ENISA-Entwurf, SD-07 Pass), Wiederholung mit Wartezeit, Rückfall auf den zuletzt gespeicherten Pass, Katalog-API `GET /api/v1/compliance/katalog` mit Anmeldeprüfung und `etag`.
* Vertrag `docs/schnittstellen/cradipa.md` (Fassung 1, gültig nach O-105) mit Testvektor der Anmeldung.
* `ppc-signer::protokoll::signierzeile_fuer`: Signierzeile mit eigener Protokollkennung je Dienst (`PPC-CRADIPA-v1`); SD-01 unverändert.
* `ci/cradipa-test.sh` und CI-Job `cradipa`: baut das echte CRADiPa auf festem Commit (245668c) und spielt den Vertrag durch.
* Neue Befunde an CRADiPa: CR-08 (EPR-Buchung ohne Idempotenz, doppelte Masse bei Wiederholung; der Shop wiederholt sie deshalb nie), CR-09 (PPWR-Antwort ohne Volumina).

## 0.3.2 (10.12.2026)

Wer: Claude im Auftrag von Wolfgang Preier (Entscheidung 10.12.2026, 01:26: statt NLnet nur FLOSS/fund). Was: Förderangaben.

* `.well-known/funding-manifest-urls`: verweist auf das gemeinsame Förder-Manifest `funding.json` im Repository ppc-sealservice; dort ist dieses Repository als Projekt „PPCShop PQ-Journal“ eingetragen.

## 0.3.1 (9.12.2026)

Wer: Claude im Auftrag von Wolfgang Preier (9.12.2026, 23:42: Sicherheitsaudit und regelmäßiger Sicherheitsbericht nach CRA, online gespeichert).

* `ci/sicherheitsbericht.sh`: Sicherheitsbericht (Markdown + JSON) mit Ampel aus cargo deny, Komponentenzahl, Geheimnissuche und eigenen Bewertungen (`sicherheit/bewertungen.toml`, wie VEX).
* Arbeitsablauf `Sicherheitsbericht`: wöchentlich, nach jedem Merge und von Hand; legt jeden Bericht auf dem Zweig `sicherheitsberichte` ab (online, mit Verlauf).
* `docs/sicherheitsaudit.md`: Verfahren, Prüfliste nach CRA Anhang I, Vorlage; `sicherheit/audits/`; `SECURITY.md`.

## 0.3.0 (9.12.2026)

Wer: Claude im Auftrag von Wolfgang Preier (Auftrag 9.12.2026 22:08). Was: Belegnummern, Zahlungsreferenz, Siegeldienste.

* Belegnummern 6-stellig (`RE-2027-000001`), Migration 0004.
* `ppc-beleg`: numerische Zahlungsreferenz mit Prüfziffern nach ISO 7064 MOD 97-10 (wie IBAN), z. B. `9382692027000001`; SQL-Funktionen `beleg.zahlungsreferenz`/`beleg.aus_zahlungsreferenz`; Doku `docs/zahlungsreferenz.md` und Shop-FAQ `oeffentlich/faq/`.
* `ppc-zeitstempel`: RFC-3161-Zeitstempel holen und vollständig prüfen; `ppc-ledger zeitstempeln`; Migration 0005 `journal.zeitstempel`.
* `ppc-worm`: S3 Object Lock COMPLIANCE mit SigV4, nie überschreiben; `ppc-ledger worm-ablegen`.
* `ppc-signer dienst`: Signierdienst im Netz (Protokoll v1, HMAC je Client, idempotent); `ppc-ledger` nutzt ihn mit `PPC_SIGNER_URL`.
* `ppc-netz`: gemeinsamer HTTP-Client (ureq, rustls mit AWS-LC).
* Verträge SD-01 bis SD-03 in `docs/schnittstellen/`, provisorisch akzeptiert von den ShopTest-Simulatoren; `ci/sim-test.sh` prüft beide Seiten samt Störungen.
* `deny.toml`: Lizenz CDLA-Permissive-2.0 (webpki-roots) erlaubt.

## 0.2.1 (9.12.2026)

Wer: Claude im Auftrag von Wolfgang Preier. Was: Stufe 0, Rest von Modulwoche 2.

* Migration 0003: `journal.export` und `journal.admin_aktion`, unveränderlich, Ablage nur zusammen mit dem passenden Ereignis.
* `ppc_db::protokoll`: Admin-Aktionen der Stufen 2 bis 4 mit Bestätigung und IT-Ticket (Kap. 41, Kap. 48); Exporte.
* `ppc-ledger veroeffentlicht`: SIEGEL_VEROEFFENTLICHT mit Commit bzw. WORM-Ziel, wiederholbar ohne Doppelbuchung.
* `ppc-ledger siegel-seite`: statische Seite `/siegel/`.
* `betrieb/siegel-taeglich.sh` mit systemd-Dienst und -Timer (02:15 Wiener Zeit); Einrichtung in `docs/betrieb-siegel.md`.
* Rauchtest um den täglichen Lauf gegen ein lokales Git-Repository erweitert.

## 0.2.0 (9.12.2026)

Wer: Claude im Auftrag von Wolfgang Preier. Was: Stufe 0, Modulwoche 2 (Siegel, Nummernkreise).

* `ppc-siegel`: Siegelformat v1, Ed25519 + ML-DSA-65 (AWS-LC), beide Signaturen Pflicht.
* `ppc-signer`: Signierdienst mit Schlüsseln je Zweck, Anschlussprüfung und Protokoll; CLI.
* `ppc-ledger siegeln` und `siegel-export`; Merkle-Wurzel über die Beleg-Hashes.
* Migration 0002: `journal.siegel` mit `journal.siegel_ablegen()`, Schema `beleg` mit lückenlosen Nummernkreisen.
* `ppc-verify siegel`: Prüfung ohne Shop mit RustCrypto (`ed25519-dalek` 3, `ml-dsa`).
* Journal-Export mit `doc_sha256`; Rauchtest bis zur Siegelprüfung.
* `ed25519-dalek` 3 wegen RUSTSEC-2026-0620 in `curve25519-dalek` 4.

## 0.1.2 (9.12.2026)

Wer: Claude im Auftrag von Wolfgang Preier. Was: Durchsicht nach Woche 1.

* `ppc-core journal-export`: Journal als JSON Lines für `ppc-verify kette` (Kap. 06 Ebene 4).
* Rauchtest in `ci/db-test.sh`: migrieren, buchen, exportieren, prüfen.
* `docs/sedat-kern.md`: Befund zu sedat 0.2.14 und Lücken SK-1 bis SK-5.
* README und `docs/stufe-0.md` auf Stand gebracht (Kap. 05 nennt PostgreSQL 18 bereits; Tests auf 16 und 18).
* Bestätigung der 21 Typen `nur_information` (Wolfgang Preier, 9.12.2026).

## 0.1.1 (9.12.2026)

Wer: Claude im Auftrag von Wolfgang Preier. Was: Stufe 0, Woche 1, TLS zur Datenbank.

* `ppc_db::verbindung`: TLS 1.3 mit X25519MLKEM768 zuerst, klassischer Rückfall nur mit Schalter und gezählt (ADR-30).
* `ppc-core migrieren` über das Netz nur mit TLS (`PPC_DATABASE_CA`).
* `ci/tls-zertifikate.sh`, TLS-Tests in `ci/db-test.sh`, CI-Job gegen PostgreSQL 18 mit OpenSSL 3.5.

## 0.1.0 (9.12.2026)

Wer: Claude im Auftrag von Wolfgang Preier. Was: Stufe 0, Modulwoche 1, erster Teil (ShopPlan 1.0.20).

* Rust-Workspace mit `ppc-uhr`, `ppc-journal`, `ppc-verify`, `ppc-db`, `ppc-core`, `ppc-ledger`.
* Hash-Vertrag v1 in Rust, SQL und (getrennt geschrieben) in `ppc-verify`; 20 feste Testvektoren `journal/vektoren-v1.json`.
* Migration 0001: Rollen, Journal, Typenverzeichnis, `journal.buchen()`, Schutz-Trigger, DDL- und DROP-Sperre; Rückwärtsskript.
* Datenbanktests JOU-01, JOU-02, JOU-04, Idempotenz, gemeinsame Transaktion.
* CI-Skripte unabhängig von GitHub und GitHub-Workflow: Format, Clippy, Tests, Datenbanktests, Geheimnissuche, cargo-deny, SBOM, reproduzierbarer Build.
* `jiff` statt `chrono` (RUSTSEC-2026-0543), Rust ab 1.88 (RUSTSEC-2026-0385 in `ctutils`).
* Grundgerüst der Transparenzseite mit `security.txt`.
