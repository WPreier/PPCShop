# Shoplab · Teststand vom 21.12.2026

Co-Autor: OpenAI Codex

Debian 13, Benutzer shopdeploy, Verzeichnis ~/shoplab. Bestehende Dienste BMDHelp und Ollama bleiben getrennt. Nur für Testdaten. HTTPS auf der LAN-Adresse. Weiterleitung vom Arbeitsplatz über die öffentliche IP geprüft. Keine produktiven Bestellungen.

| Dienst | Stand | Interne Funktion |
|---|---|---|
| shoplab-sedat | 3755b5f | TLS 18443 · /account → 18096 (PROXY off) · / → 19080 (PROXY v2) |
| shoplab-portal | 0.8.32 | 127.0.0.1:18096 · ppc_portal |
| shoplab-seda | 06f97c3 | 19080, statische Testseite aus www, PROXY v2 obligatorisch. |
| shoplab-mcon | 66e6e14 | 18687 API, 18688 Administration. Nur discard, Test-UI aus, keine echte Zustellung. |
| shoplab-db | PostgreSQL 18.7 | Rootless Quadlet ohne Netzwerk, privater Socket unter run/pg, SCRAM. |
| shoplab-admin | 0.8.32 | 127.0.0.1:18095 · ppc_core · admin.shoplab.ppc.at:19443 |

SeDat bindet TLS an 192.168.191.130:18443. Die übrigen Shoplab-TCP-Dienste bleiben auf Loopback. Das schützt nicht vor anderen lokalen Prozessen. Die vier Benutzer-Units laufen unter derselben UID, PostgreSQL im Container. Vor echten Daten Benutzer und Geheimnisse trennen. Kein öffentlicher Betrieb der Debug-Builds. Bei SeDat ergänzte Cargo im Server-Build die Abhängigkeit aws-lc-rs in Cargo.lock. Original unter sources/lock.orig. Vor Freigabe den Lockfile-Abgleich im Quellprojekt wiederholen.

## Nachprüfung als shopdeploy

```sh
cd ~/shoplab
systemctl --user is-active shoplab-{db,admin,mcon,seda,sedat}
ss -ltn
curl --noproxy '*' --resolve shoplab.ppc.at:18443:192.168.191.130 https://shoplab.ppc.at:18443/
curl -fsS http://127.0.0.1:18095/v1/gesund
python3 bin/mailtest.py
```

Die Mailprobe aus betrieb/shoplab-mcon.py erstellt eine Testnachricht und prüft Signaturversion, Annahme, Wiederholung und Konflikt. Das Geheimnis liegt in secrets/mcon.yaml. Keine Schlüssel in Git oder Drive. Am 18.12. liefen 16 Journaltests erfolgreich, die zehn Migrationen waren wiederholbar. HTTPS 200, abweichender Host 421, direkte Backend-Anfrage und beide API-Pfade über SeDat 403. Der Neustart der vier Anwendungsdienste wurde geprüft. Kein vollständiger Host-Neustart. Das lokale Konfigurationsarchiv unter backup enthält keine Schlüssel oder Datenbestände.

Der lokale Dump backup/shoplab-20261218.dump wurde in die separate Datenbank shoplab_restore_20261218 zurückgespielt. Alle zehn Migrationseinträge waren vorhanden. Beide Datenbanken liegen im gleichen Cluster. Die Sicherung schützt damit noch nicht vor einem Ausfall des Hosts.

## Neue Version einspielen

Autor: Claude im Auftrag von Wolfgang Preier, 23.12.2026. Alles als `shopdeploy` in `~/shoplab`. `NNNN` steht für die Version ohne Punkte, bei 0.8.32 also `0832`.

| Aus dem Repository | Auf dem Server |
|---|---|
| `ppc-admin`, `ppc-core` (auf dem Server gebaut) | `bin/admin-NNNN`, `bin/core-NNNN` |
| `betrieb/shoplab/{index.html,sprachen.js,lab.js,portal.js}` | Webroot des Shops `www` |
| `betrieb/admin/{index.html,sprachen.js,admin.js}`, `docs/vorlagen/artikel-v1.csv` | Webroot der Administration `admin-web` |
| `betrieb/admin/publish_catalog.py` | `bin/publish_catalog.py` |
| `betrieb/shoplab-portal.service`, `betrieb/admin/shoplab-probes.service` | Benutzer-Units von `shopdeploy` |

1. Quellstand des freigegebenen Commits mit `git -c core.autocrlf=false archive` erzeugen und nach `releases/<Commit>` übertragen. Auf dem Server gibt es keinen Git-Checkout. Dort mit den Pfaden unten bauen und die Programme unter dem neuen Namen in `bin` ablegen. Die alten Programme bleiben liegen. `--offline` nur weglassen, wenn eine neue Fremdabhängigkeit dazugekommen ist.
2. Unter `backup` einen Ordner für die laufende Version anlegen. Webroots, Units samt Ergänzungen (`*.service.d`) und `publish_catalog.py` dorthin sichern und ein Rückfallskript bereitlegen. Datenbank mit `pg_dump -Fc` über `podman exec` im Container `shoplab-db` sichern und den Dump mit `pg_restore -l` prüfen. `shopctl backup` verlangt ein interaktives Terminal und geht nicht in einem Skript.
3. Prüfen, ob seit der laufenden Version Migrationen dazugekommen sind: `git diff --stat <alter Commit>..<neuer Commit> -- migrationen`. Nur dann mit dem neuen `core-NNNN migrieren` ausführen.
4. `systemctl --user stop shoplab-probes.timer`, damit `publish_catalog.py` nicht mitten im Tausch läuft. Dateien und Units ersetzen. Bei `shoplab-admin` steht der Programmname in `~/.config/systemd/user/shoplab-admin.service.d/console.conf`. Diese Datei liegt nicht im Repository und wird von Hand angepasst. `catalog.json` im Webroot nicht überschreiben, die Datei entsteht auf dem Server.
5. `systemctl --user daemon-reload`, danach `systemctl --user restart shoplab-admin shoplab-portal shoplab-seda shoplab-internal-seda`.
6. Prüfen: `curl -fsS http://127.0.0.1:18095/v1/gesund` nennt die neue Version. `systemctl --user start shoplab-probes.service` läuft ohne Fehler. Danach `systemctl --user start shoplab-probes.timer`. Shop und Anmeldeseite in zwei Sprachen öffnen, danach einmal mit Passkey anmelden.

Bauen als `shopdeploy` im Ordner des Quellstands. Aus einer root-Sitzung scheitert `podman exec` mit `runuser`, dort das Skript mit `systemd-run` starten.

```sh
# als shopdeploy
export RUSTUP_HOME=~/shoplab/rustup CARGO_HOME=~/shoplab/cargo CARGO_TARGET_DIR=~/shoplab/dev-admin/target
~/shoplab/cargo/bin/cargo build --release --locked --offline -p ppc-core -p ppc-admin

# als root
systemd-run --machine=shopdeploy@.host --user --pipe --wait --collect -q /usr/bin/bash <Skript>
```

Ein Beispiel ist `~/shoplab/releases/deploy-0832.sh` auf dem Server, damit wurde 0.8.32 am 23.12.2026 eingespielt.

Rückfall: `shoplab-probes.timer` anhalten, Webroots, Units samt Ergänzungen und `publish_catalog.py` aus der Sicherung zurückkopieren, `daemon-reload` und Neustart wie oben, Timer wieder starten. Die Datenbank bleibt, solange keine Migration dazugekommen ist.

Die Versionsangabe in den Adressen `?v=NNNN` der beiden `index.html` muss bei jeder Version mitgehen. Sonst zeigen Browser alte Skripte aus dem Zwischenspeicher.

## TLS und externe Weiterleitung

SeDat lädt fullchain.pem und privkey.pem aus ~/shoplab/secrets/tls/le-20261220/ mit Modus 0600. Keine Schlüssel in Git oder Drive. Der Webhook ist aufgeschoben. Vor dem 20.03.2027 manuell erneuern. Der tägliche shoplab-tls-check.timer prüft die Testseite und mindestens 30 Tage Restlaufzeit. Fehler stehen im Benutzerjournal, kein externer Alarm. Keine absichtlich falschen Host-Anfragen im Timer, da SeDat die Prüfadresse sperrt.

Routerziel für öffentliches TCP 443 ist 192.168.191.130 Port 18443. Quelladressen erhalten. Bei internem Split-DNS den hohen Port verwenden, bis eine lokale Weiterleitung besteht. Keine Weiterleitung zu Seda, M-Con oder Admin. Statische Simulation mit sechs Musterartikeln. Besucherdienst, AP-11/12-Versand, echte Siegel, Replikation und externe Wiederherstellung bleiben offen.

## Shoplab-Testkatalog

Co-Autor: OpenAI Codex. Aus betrieb/shoplab ausschließlich index.html, sprachen.js, lab.js und portal.js nach ~/shoplab/www übernehmen. Vorherigen Stand sichern und shoplab-seda neu starten. Ohne Anmeldedaten, dauerhafte Speicherung oder Übertragung von Bestellungen. Der Warenkorb lebt im Arbeitsspeicher der Seite. Testpreise und Steuerberechnung dienen nur der Vorschau.

Browserprobe mit installiertem Edge und playwright-core im Node-Suchpfad über `node betrieb/shoplab-test.cjs https://shoplab.ppc.at/`. Für diese URL verwendet der Test die öffentliche IP direkt, mit normaler TLS-Prüfung. Getrennt im LAN über Port 18443 testen. Beide Wege am Arbeitsplatz mit 390 und 1366 Pixel Breite geprüft. Kein unabhängiger Test aus einem Fremdnetz.

## Interne Administration · 0.8.32

Eigener Listener https://admin.shoplab.ppc.at:19443/ ohne öffentliche Weiterleitung. SeDat prüft die Quelladresse für Oberfläche und API getrennt. Die Liste enthält zunächst nur den Arbeitsplatz. Bei Adressänderung beide Einträge in conf/admin-sedat.toml prüfen. Eigene Benutzer-Units shoplab-internal-sedat und shoplab-internal-seda. Keine Testskripte im Webroot. Der Browser ruft /api/v1 auf, SeDat entfernt /api. Die Rust-API hört weiter nur auf Loopback. RP-ID admin.shoplab.ppc.at und Origin einschließlich Port 19443 müssen übereinstimmen.

[Interaktive Serverkonsole vor Ort oder per SSH](console.md) · Co-Autor OpenAI Codex. Die Browseransicht für Konten ist schreibgeschützt. Beide Zertifikate vor 20.03.2027 erneuern. Der Webhook ist aufgeschoben.

[AP-11 · Lokaler Testempfänger und Warteschlange](ap11.md)

[AP-12 · Mailtest ohne Zustellung](ap12.md)

## Artikelpflege und Veröffentlichung · 0.8.32

Co-author OpenAI Codex. PPCShop 0.8.32 führt ein zentrales Nummernregister für Lieferanten, Hersteller, Warengruppen, Artikel und Kundenreferenzen ein. Eine Hauptgruppe bestimmt die Kalkulation. Weitere Zuordnungen und mehrere Eltern ermöglichen alternative Navigationswege ohne Artikelkopien. Direktkunden erhalten eigene Nummern.

[Shop im Büronetz](https://shoplab.ppc.at:18443/) über Port 18443 öffnen. Öffentlich gilt HTTPS-Port 443.

Co-author OpenAI Codex. [Artikelpflege](https://admin.shoplab.ppc.at:19443/?view=manage) im freigeschalteten Netz öffnen. [Öffentlicher Testshop](https://shoplab.ppc.at/). Keine Aufträge oder Zahlungen. Nur veröffentlichbare Testdaten verwenden.

1. Ab Stufe 2 unter **Stammdaten** Hersteller, Warengruppe und Lieferant anlegen. Neue Gruppen rechnen auf Cent mit 20 % USt. Bestehende Gruppen können auf …9,90 oder …,90 runden. Beispiel mit 10 Euro EK netto, 20 % Aufschlag, 10 % Mindestaufschlag und Cent-Rundung ergibt 14,40 Euro brutto ohne Nebenkosten.
2. Artikel anlegen, kopieren oder das CSV-Muster herunterladen. UTF-8, Semikolon, maximal 500 Datenzeilen und 1 MB. Spalten zuordnen und jeweils eine Zeile zur Prüfung öffnen. Stammdaten per Registernummer referenzieren. Die Vorschau schreibt nichts. Jede Variante erhält eine eigene Nummer A-123456 und eine MPN und optional eine GTIN. Ein JPEG oder PNG wird im Browser als JPEG auf 400 × 400 Pixel eingepasst. Keine personenbezogenen Daten in Bilder oder Texte aufnehmen.
3. Begründung eingeben, Entwurf speichern und Preis prüfen. Speichern entfernt eine bisherige Freigabe. Bei Testbestand ab eins kann Stufe 3 die externe Verfügbarkeit für fehlende Lagerregeln bestätigen und die gespeicherte Version samt Preis mit Passkey freigeben. Änderungen in einem zweiten Fenster führen bei veralteter Version zu HTTP 409. Neu laden und vergleichen.
4. Nach etwa 15 Sekunden den Shop neu laden. Mit Artikelnummer suchen, Sprache und Darstellung wechseln, PDF über den Druckdialog speichern und Warenkorb simulieren. Danach sperren und erneut laden. Zum Entsperren als Entwurf speichern und neu freigeben. Archivieren ist endgültig, der Verlauf bleibt erhalten.

Migration 0016 und **ppc-core export-showcase** liefern ausschließlich freigegebene Felder der letzten passenden Revision. **shoplab-probes.service** ruft **publish_catalog.py** auf, ersetzt **www/catalog.json** atomar und lädt Seda per HUP neu. Bei Fehlern kann der bisherige Stand sichtbar bleiben. Dienststatus, Journal und öffentliche Datei kontrollieren. Für eine sofortige Rücknahme bei Ausfall die öffentliche Seite bis zur Prüfung deaktivieren. Die sechs festen Muster bleiben separat sichtbar.

Grenzen des Tests sind 1.000 Artikel in der Adminliste, 100 Verlaufseinträge je Artikel, manuelle Stückzahl ohne Lagerbuchung, ein Bild und eine Variantenbezeichnung je Artikel. Massenübernahme, Variantenfamilien, Hersteller-PDFs und übersetzte Produkttexte bleiben offen.

### Nummernregister und Hierarchie

Unter **Artikelpflege → Nummernregister** nach Name, Nummer oder bisherigem Schlüssel suchen. Migration 0017 registriert Bestand und Neuzugänge in derselben Transaktion wie die jeweilige Änderung. Neue interne Nummern beginnen bei 10001. l- bezeichnet Lieferanten, h- Hersteller, w- Warengruppen und k- Kundenreferenzen. Die gemeinsame Folge darf Lücken haben. Eine leere Artikelnummer vergibt eine freie Nummer von A-000001 bis A-999999. Bestehende Artikelnummern bleiben gültig. Für Kundenreferenzen eindeutige externe Kennungen verwenden. Sie erzeugen keinen Zugang. Belegnummern bleiben separat.

Zwei gleichnamige Lieferanten anlegen und die Nummern vergleichen. Zwei Obergruppen und eine Untergruppe mit einem Hauptpfad und einem zusätzlichen Elternteil anlegen. Die Untergruppe beim Artikel als Hauptgruppe wählen und bei Bedarf weitere Gruppen ergänzen. Mehrfachauswahl mit Strg oder Cmd. Nur die Hauptgruppe des Artikels bestimmt die Kalkulation. Nach Freigabe erfasst der Shopfilter alle Zuordnungen und deren Vorfahren. Angezeigt wird der Hauptpfad. Unter **Hierarchie bearbeiten** einen Nachfahren als Obergruppe versuchen. Die Änderung muss scheitern. Vor einer Änderung der Eltern aktive Artikel im betroffenen Teilbaum zurückziehen, danach prüfen und wieder freigeben.

Co-author OpenAI Codex. ShopLab 0.8.32 ordnet Artikel nach Hersteller, Lieferant, Herstellerartikelnummer und optionaler Charge eindeutig zu. Gruppen vererben öffentliche Merkmale über den Hauptpfad und unterstützen automatische Zuordnungen. Die Admin-Anmeldung bietet optional ein Cookie für den eigenen PC mit zwei Stunden Leerlauf und zwölf Stunden Höchstdauer.

### Anmeldung, Chargen und automatische Gruppen

- Am eigenen PC beim nächsten Login das Kästchen unter der Kontokennung auswählen. Ein bestehender Login wird dadurch nicht rückwirkend verlängert. Der Host-Cookie bleibt höchstens zwölf Stunden ab Anmeldung bestehen. Der Server beendet die Sitzung nach zwei Stunden Leerlauf, standardmäßig nach 30 Minuten. Eingabe, Klick und Scrollen in der sichtbaren Administration melden Aktivität höchstens alle fünf Minuten. Bei Abmeldung wird das Cookie gelöscht. Die artikelbezogene Passkey-Freigabe bleibt erforderlich.
- Im Editor und seinem CSV-Muster gibt es die optionale Spalte **batch**. MPN und Charge werden außen getrimmt und unterscheiden Groß- und Kleinschreibung. Zweimal dieselbe Kombination ohne Charge ergibt einen Konflikt, auch bei archivierten Artikeln. Lieferant oder Charge wechseln und als eigene Artikelnummer speichern. Die gleiche GTIN ist für dieselbe Hersteller-MPN-Kombination zulässig. Der alte CSV-Schnellentwurf ohne Lieferant ist nur eine Vorstufe. Vor Freigabe im Editor vervollständigen. Es gibt noch keine chargenweise Lagerbewegung.
- Unter **Hierarchie bearbeiten** vererbbare öffentliche Merkmale eintragen, etwa **RAM_GB=16**. Eine Zeile pro Schlüssel. Die nähere Hauptgruppe überschreibt ihre Vorfahren, der Artikel überschreibt die Gruppe. Nebenpfade liefern keine Vorgaben. Entwurf neu speichern und die aufgelösten Werte vor der Freigabe prüfen. Keine vertraulichen Angaben eintragen.
- Für eine automatische Warengruppe z. B. **RAM_GB**, **Mindestens**, **16** und **600,00** Euro Höchstpreis einstellen. Der nächste Export berücksichtigt alle passenden veröffentlichten Artikel. Der Preis ist inklusive, der Zahlenvergleich akzeptiert nichtnegative ganze Zahlen. Die Option zur Verfügbarkeit wertet nur die Testmenge aus. Im Shop lässt sich jeweils ein Merkmal mit Gruppe und Textsuche kombinieren.

### AP-14 · Direktkunden ohne Altdaten

Wolfgang Preier hat am 21.12.2026 für PPCShop den Neustart ohne Datenübernahme entschieden. O-40 ist hier nicht anwendbar. Das Register vergibt eine neue Kundennummer ohne alte Referenz. Die frühere Importfunktion bleibt für andere Shops erhalten.

1. [Direktkunden öffnen](https://admin.shoplab.ppc.at:19443/?view=customers), **Kunden anlegen** wählen und ausschließlich erfundene Daten verwenden. Mindestens einen namentlichen Kontakt mit einer E-Mail-Adresse unter .invalid und eine Rechnungsadresse erfassen. Weitere Lieferadressen und Ansprechpartner sind optional.
2. Zahlungsziel, Skontofrist, Rabatte und Bruttokreditlimit in EUR eintragen. Artikelbezogene Preise werden netto erfasst. Ein zu spätes Skonto, doppelte E-Mail-Adressen oder eine bereits verwendete UID müssen abgewiesen werden. Für jeden Speichervorgang eine Begründung angeben.
3. Ab Stufe 2 als Entwurf speichern. Ab Stufe 3 bei positivem Kreditlimit den Rechnungskauf für diese Version mit Passkey freigeben. Änderungen führen wieder zum Entwurf. Sperren und erneute Freigabe prüfen. Eine Sperre hebt die Testfreigabe sofort auf. Den Verlauf und die Nummer im Register kontrollieren.
4. Eine Testfreigabe erzeugt weder ein Konto noch eine Einladung, eine Bestellung oder einen Beleg. Die echte Abrechnung steht noch aus.

Die internen API-Pfade unter **/api/v1/customers** sind GET für die Liste und POST mit **/save**, **/lock** oder **/release**. Migration 0020 bewahrt die Versionen auf. Der Rückbau bricht bei vorhandenen Kundendaten ab.

### Optionaler Import für andere Shops

Für PPCShop abgeschaltet. Nur für eine getrennte Laborinstallation eines späteren Shops ist **PPC_LAB_LEGACY_IMPORT=1** vorgesehen. Die folgenden Schritte betreffen ausschließlich diesen Modus.

Co-author OpenAI Codex. [Kunden öffnen](https://admin.shoplab.ppc.at:19443/?view=customers). Im Testbetrieb ausschließlich erfundene Daten verwenden. Kundenadressen für E-Mail müssen auf .invalid enden. Die übrigen Felder werden nicht anonymisiert. Übernommene Datensätze bleiben in der Testdatenbank und ihren Sicherungen erhalten.

1. Ab Stufe 2 **Alle vier Muster laden** oder die CSV-Muster bzw. Kopfzeilen herunterladen. Die Kundendatei ist Pflicht. Adressen, offene Posten und Verträge sind optional und müssen auf Kundennummern desselben Pakets verweisen. Die Alt-ID bleibt einschließlich führender Nullen erhalten. Eine vorhandene Kundenreferenz mit derselben Alt-ID wird angezeigt und bei Freigabe wiederverwendet. Die Quelle ist kein eigener Nummernkreis.
2. UTF-8 und Semikolon verwenden. Maximal 500 Zeilen pro Datei und 48 KiB für das serialisierte Paket. Bei abweichenden Überschriften jede Spalte genau einmal zuordnen. Nach erfolgreicher Übernahme verwendet der Dialog Zuordnungen aus den letzten 50 Paketen derselben Quelle als Vorschlag. Die Quelle darum vor der Dateiauswahl setzen.
3. **Probelauf ohne Speichern** wählen. Prüfen, ob Nummer 000001, Sperre, 14 Tage Zahlungsziel, Lieferanschrift, offener Posten über EUR 12,00 und Vertragsstand stimmen. Bei einem zweiten Kunden Summen je Währung getrennt abgleichen. Bei Konflikten die Quelldaten prüfen. Geänderte Datensätze werden nicht automatisch zusammengeführt.
4. Ab Stufe 3 den Abgleich bestätigen und das Paket mit Passkey in den Testbestand übernehmen. Dabei schreibt der Server alle Datensätze in einer Transaktion und vergleicht sie vor Abschluss mit der Vorschau. Die Wiederholung desselben Pakets zeigt die vorhandene Prüfsumme. Es entstehen keine Buchungen, Einladungen, Mandate oder Kreditfreigaben.

Die internen Endpunkte **GET /api/v1/customers**, **POST /api/v1/customers/preview** und **POST /api/v1/customers/apply** sind im Labormodus verfügbar. Migration 0019 schützt übernommene Pakete vor einem versehentlichen Rückbau. Bei einem späteren Shop mit Übernahme ist O-40 neu zu bewerten.


### Persönlichen Zugang testen

1. Unter [Kunden](https://admin.shoplab.ppc.at:19443/?view=customers) einen freigegebenen fiktiven Kunden auswählen, Begründung eingeben und **Einladen** beim gewünschten Kontakt mit Admin-Passkey bestätigen. Code vertraulich persönlich übergeben. Kein Mailversand. Ein neuer Code ersetzt den vorherigen. Das Feld verschwindet nach zwei Minuten. Der Code gilt 24 Stunden.
2. [Kundenkonto](https://shoplab.ppc.at/#account) oder [LAN-Zugang](https://shoplab.ppc.at:18443/#account) öffnen. Code eingeben, Passkey anlegen und Anmeldung bestätigen. Namen und Kundennummer nach Neuladen prüfen. Abmelden und prüfen, dass der Code verbraucht ist. Mit Passkey erneut anmelden.
3. Kunden sperren. Shop neu laden und abgewiesene Anmeldung prüfen. Erneute Freigabe aktiviert einen gebundenen Schlüssel nur bei identischer Kundennummer, identischem Namen und identischer E-Mail. Kontaktidentitäten nie neu vergeben. Pro Kontakt ein Passkey und eine gleichzeitige Sitzung für höchstens zwei Stunden. Kein selbstständiges Zurücksetzen. Der Gastwarenkorb bleibt eine getrennte Simulation.
4. Für den Edge-Test SHOPLAB_PORTAL_TEST=1 mit isolierter Admin-Testumgebung, Portal auf 19866 und einem Hilfsprozess verwenden, der nur die erste Einladung verfallen lässt. Ablauf, Registrierung, Cookie, Abmeldung, Wiederverwendung, Doppelregistrierung und Sperre prüfen. Schlüsselwiederherstellung und automatische Sperrmeldungen für Kunden sind vor Produktivbetrieb noch offen.

Co-author OpenAI Codex. ShopLab 0.8.32 ermöglicht persönliche Einladungen nach Rechnungsfreigabe. Der Administrator bestätigt Kontakt und Fassung mit Passkey. Die Kontaktperson richtet im Shop einen auffindbaren Passkey ein. Änderungen und Sperren beenden Sitzungen und offene Einladungen.

Migration 0021 einspielen, Rolle ppc_portal mit lokalem Socket-Zugang und privater secrets/portal.env für PPC_DATABASE_URL einrichten. betrieb/shoplab-portal.service installieren und betrieb/shoplab-portal.toml vor der SeDat-Standardroute einfügen. Beim Rückfall zuerst Route und Dienst abschalten. Datenbankschema erhalten.

POST /api/v1/customers/invite · POST /account/{register,login}/{start,finish} · POST /account/me · POST /account/logout · Secure, HttpOnly, SameSite=Strict.

Co-author OpenAI Codex. ShopLab benötigt SeDat 0.3.3 für die pfadabhängige PROXY-Einstellung. Das Portal nimmt gestreamte JSON-Anfragen an und hält die Grenze von 32 KiB auch ohne Content-Length ein. Mit SHOPLAB_PORTAL_PROXY=1 läuft der Browsertest über den isolierten TLS-Proxy auf Loopback-Port 19867. Cargo ergänzte auf dem Build-Host die bereits verfügbare Abhängigkeit aws-lc-rs offline im SeDat-Lockfile.


### Testbestellung auf Rechnung

1. In der [Artikelpflege](https://admin.shoplab.ppc.at:19443/?view=manage) einen Artikel mit externem Testbestand veröffentlichen. Fiktiven Kunden freigeben, Kontakt einladen und im [Kundenkonto](https://shoplab.ppc.at/#account) anmelden. Gastmuster verschwinden nach der Anmeldung. Neuladen leert den Warenkorb im Arbeitsspeicher.
2. Bruttopreis prüfen. Es gilt der niedrigere Betrag aus individuellem Artikelnettopreis und rabattiertem Listennetto. Keine Addition. Artikel unter dem Mindestaufschlag bleiben ausgeblendet. Im Labor gelten 20 % USt., Bruttorundung pro Stück, kostenloser Versand und höchstens 50 verschiedene Artikel mit je bis zu 99 Stück.
3. Rechnungs- und Lieferadresse auswählen. Die gewählte Rechnungsadresse kann als Lieferadresse dienen. Konditionen prüfen und Testbestellung bestätigen. LAB-Nummer, Adressen, Preise und Steuer im Verlauf kontrollieren. Die Administration zeigt beim Kunden dessen Einträge unter den letzten 100 Shopbestellungen.
4. Mit drei Stück Bestand, 11,34 EUR netto pro Stück und 27,22 EUR Kredit prüfen. Vier Stück scheitern am Bestand, drei am Kredit. Ein Stück bestellen und denselben Auftrag erneut übermitteln. Die Nummer muss gleich bleiben. Zwei parallele Anfragen für den Restkredit dürfen nur einen weiteren Auftrag erzeugen. Geänderte Preise, falsche Adressen und Kundensperre prüfen.
5. Das Labor zieht alle Testaufträge von der veröffentlichten Menge und vom Kundenlimit ab. Keine automatische Auffüllung oder Kreditfreigabe. Storno, echte Lagerreservierung, offene Forderungen und Journalbuchung bleiben offen. Migration 0022 verweigert den Rückbau mit vorhandenen Bestellungen.

Co-author OpenAI Codex. ShopLab 0.8.32 verbindet Kundenpreise, Adressauswahl, Kreditrahmen und externen Testbestand mit Testbestellungen auf Rechnung. Eine Bestätigung und die letzten 50 Bestellungen sind pro Kontakt abrufbar. Nur österreichische Adressen, keine Fakturierung, Mail, Zahlung oder Auslieferung.

POST /account/account · POST /account/quote · POST /account/place
