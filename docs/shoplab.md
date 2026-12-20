# Shoplab · Teststand vom 20.12.2026

Co-Autor: OpenAI Codex

Debian 13, Benutzer shopdeploy, Verzeichnis ~/shoplab. Bestehende Dienste BMDHelp und Ollama bleiben getrennt. Nur für Testdaten. HTTPS auf der LAN-Adresse. Weiterleitung vom Arbeitsplatz über die öffentliche IP geprüft. Keine produktiven Bestellungen.

| Dienst | Stand | Interne Funktion |
|---|---|---|
| shoplab-sedat | d1f7d41 | TLS 18443, HTTP 18080/18081, Host shoplab.ppc.at. Nur Catch-all zu Seda über PROXY v2. |
| shoplab-seda | 06f97c3 | 19080, statische Testseite aus www, PROXY v2 obligatorisch. |
| shoplab-mcon | 66e6e14 | 18687 API, 18688 Administration. Nur discard, Test-UI aus, keine echte Zustellung. |
| shoplab-db | PostgreSQL 18.7 | Rootless Quadlet ohne Netzwerk, privater Socket unter run/pg, SCRAM. |
| shoplab-admin | PPCShop 0.8.7 | 18095, Rolle ppc_core. Keine SeDat-Route und kein Admin-Konto eingerichtet. |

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

## TLS und externe Weiterleitung

SeDat lädt fullchain.pem und privkey.pem aus ~/shoplab/secrets/tls/le-20261220/ mit Modus 0600. Keine Schlüssel in Git oder Drive. Der Webhook ist aufgeschoben. Vor dem 20.03.2027 manuell erneuern. Der tägliche shoplab-tls-check.timer prüft die Testseite und mindestens 30 Tage Restlaufzeit. Fehler stehen im Benutzerjournal, kein externer Alarm. Keine absichtlich falschen Host-Anfragen im Timer, da SeDat die Prüfadresse sperrt.

Routerziel für öffentliches TCP 443 ist 192.168.191.130 Port 18443. Quelladressen erhalten. Bei internem Split-DNS den hohen Port verwenden, bis eine lokale Weiterleitung besteht. Keine Weiterleitung zu Seda, M-Con oder Admin. Statische Simulation mit sechs Musterartikeln. Besucherdienst, AP-11/12-Versand, echte Siegel, Replikation und externe Wiederherstellung bleiben offen.

## Shoplab-Testkatalog

Co-Autor: OpenAI Codex. Aus betrieb/shoplab ausschließlich index.html und lab.js nach ~/shoplab/www übernehmen. Vorherigen Stand sichern und shoplab-seda neu starten. Ohne Anmeldedaten, dauerhafte Speicherung oder Übertragung von Bestellungen. Der Warenkorb lebt im Arbeitsspeicher der Seite. Testpreise und Steuerberechnung dienen nur der Vorschau.

Browserprobe mit installiertem Edge und playwright-core im Node-Suchpfad über `node betrieb/shoplab-test.cjs https://shoplab.ppc.at/`. Für diese URL verwendet der Test die öffentliche IP direkt, mit normaler TLS-Prüfung. Getrennt im LAN über Port 18443 testen. Beide Wege am Arbeitsplatz mit 390 und 1366 Pixel Breite geprüft. Kein unabhängiger Test aus einem Fremdnetz.

## Interne Administration · 0.8.10

Eigener Listener https://admin.shoplab.ppc.at:19443/ ohne öffentliche Weiterleitung. SeDat prüft die Quelladresse für Oberfläche und API getrennt. Die Liste enthält zunächst nur den Arbeitsplatz. Bei Adressänderung beide Einträge in conf/admin-sedat.toml prüfen. Eigene Benutzer-Units shoplab-internal-sedat und shoplab-internal-seda. Keine Testskripte im Webroot. Der Browser ruft /api/v1 auf, SeDat entfernt /api. Die Rust-API hört weiter nur auf Loopback. RP-ID admin.shoplab.ppc.at und Origin einschließlich Port 19443 müssen übereinstimmen.

Erstzugang auf ppclmt2 mit sudo -u shopdeploy -H /home/shopdeploy/shoplab/bin/admin-erstzugang wolfgang "Wolfgang Preier". Einmalcode nur an der eigenen Konsole lesen und direkt in der internen Seite eingeben. Keine Übermittlung per Chat. Weitere Schlüssel gemäß Stufe 4. Der Timer shoplab-tls-check prüft beide Zertifikate und die Zugriffssperre vom Server aus. Der Webhook ist aufgeschoben. Beide Zertifikate vor 20.03.2027 erneuern.

Bis zur ersten Inbetriebnahme Änderungen direkt in main integrieren. Vor jedem Push Tests, Änderungen und Ausschluss von Zugangsdaten prüfen.

### Konten und Passkeys · Co-Autor OpenAI Codex

Nach der Anmeldung „Konten & Passkeys“ öffnen. Ein synchronisierbarer Passkey reicht zum Anmelden. Fehlt ein aktiver gerätegebundener Schlüssel der Stufe 4, bleibt das Antragsformular gesperrt. Der Konsolenbefehl für den Erstzugang funktioniert nur ohne aktiven Zugang. Keine bestehenden Schlüssel löschen.

1. Mit Stufe 4 ein Konto für einen weiteren Passkey auswählen oder eine neue Kennung mit Name und geringstmöglicher Stufe vergeben. Grund erfassen, Angaben prüfen und mit Passkey freigeben.
2. Link vertraulich an das zweite zugelassene Gerät übergeben. Er bleibt fünf Minuten sichtbar. Bei Verlust Vorgang abbrechen und neu anlegen. Das Gerät braucht internes DNS und Freigabe für beide Routen. Dort Serverinhalt prüfen und mit gerätegebundenem Stufe-4-Schlüssel bestätigen.
3. Nach 24 Stunden die Übersicht erneut öffnen und mit frischer Freigabe ausführen. Code direkt an den Kontoinhaber übergeben. Unter „Passkey einrichten“ innerhalb von 24 Stunden registrieren und Anmeldung testen.
4. Browserprobe mit betrieb/admin/test.cjs ausschließlich in Wegwerfdatenbank. Sie simuliert den Gerätewechsel durch Abmeldung und erneuten Seitenaufruf. Prüfung bis Bestätigung einschließlich Abbruch des ersten Antrags. Zeitversetzte Ausführung separat in crates/ppc-admin/tests/admin_db.rs.
