# Shoplab · interner Teststand vom 18.12.2026

Co-Autor: OpenAI Codex

Debian 13, Benutzer shopdeploy, Verzeichnis ~/shoplab. Bestehende Dienste BMDHelp und Ollama bleiben getrennt. Nur für Testdaten. Kein Internetzugriff auf neue Listener. Keine produktiven Bestellungen.

| Dienst | Stand | Interne Funktion |
|---|---|---|
| shoplab-sedat | d1f7d41 | TLS 18443, HTTP 18080/18081, Host shoplab.ppc.at. Nur Catch-all zu Seda über PROXY v2. |
| shoplab-seda | 06f97c3 | 19080, statische Testseite aus www, PROXY v2 obligatorisch. |
| shoplab-mcon | 66e6e14 | 18687 API, 18688 Administration. Nur discard, Test-UI aus, keine echte Zustellung. |
| shoplab-db | PostgreSQL 18.7 | Rootless Quadlet ohne Netzwerk, privater Socket unter run/pg, SCRAM. |
| shoplab-admin | PPCShop 0.8.7 | 18095, Rolle ppc_core. Keine SeDat-Route und kein Admin-Konto eingerichtet. |

Alle TCP-Dienste binden ausschließlich an IPv4-Loopback. Das schützt nicht vor anderen lokalen Prozessen. Die vier Benutzer-Units laufen unter derselben UID, PostgreSQL im Container. Vor echten Daten Benutzer und Geheimnisse trennen. Kein öffentlicher Betrieb der Debug-Builds. Bei SeDat ergänzte Cargo im Server-Build die Abhängigkeit aws-lc-rs in Cargo.lock. Original unter sources/lock.orig. Vor Freigabe den Lockfile-Abgleich im Quellprojekt wiederholen.

## Nachprüfung als shopdeploy

```sh
cd ~/shoplab
systemctl --user is-active shoplab-{db,admin,mcon,seda,sedat}
ss -ltn
curl --noproxy '*' --resolve shoplab.ppc.at:18443:127.0.0.1 --cacert conf/test.pem https://shoplab.ppc.at:18443/
curl -fsS http://127.0.0.1:18095/v1/gesund
python3 bin/mailtest.py
```

Die Mailprobe aus betrieb/shoplab-mcon.py erstellt eine Testnachricht und prüft Signaturversion, Annahme, Wiederholung und Konflikt. Das Geheimnis liegt in secrets/mcon.yaml. Keine Schlüssel in Git oder Drive. Am 18.12. liefen 16 Journaltests erfolgreich, die zehn Migrationen waren wiederholbar. HTTPS 200, abweichender Host 421, direkte Backend-Anfrage und beide API-Pfade über SeDat 403. Der Neustart der vier Anwendungsdienste wurde geprüft. Kein vollständiger Host-Neustart. Das lokale Konfigurationsarchiv unter backup enthält keine Schlüssel oder Datenbestände.

Der lokale Dump backup/shoplab-20261218.dump wurde in die separate Datenbank shoplab_restore_20261218 zurückgespielt. Alle zehn Migrationseinträge waren vorhanden. Beide Datenbanken liegen im gleichen Cluster. Die Sicherung schützt damit noch nicht vor einem Ausfall des Hosts.

## Vor öffentlicher Freigabe

Lokales Testzertifikat mit 14 Tagen Laufzeit ersetzen. SeDat sendet action/domain/fqdn/token an einen HTTPS-Webhook. Für Standard-acme-dns einen passenden Adapter oder einen getrennten Zertifikatsclient mit sicherem Reload vorsehen. API-URL und CNAME am autoritativen DNS bestätigen. Keine DNS-Zugangsdaten in den Webroot legen. Zuerst Test-CA, Erneuerung und Zugangssperre für fremde Nutzer testen. Nur die geschützte TLS-Route freigeben. Öffentliches 80/443, echter Besucherdienst, AP-11/12-Versand, echte Siegel, Replikation und externe Wiederherstellung sind offen.
