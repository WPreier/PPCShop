# Interne Passkey-Probe · 20.12.2026

Co-Autor: OpenAI Codex

Die Oberfläche läuft separat auf https://admin.shoplab.ppc.at:19443/ und bleibt vom öffentlichen Shop getrennt. Nur index.html, sprachen.js, admin.js und die Artikelvorlage werden an Seda übergeben. SeDat entfernt das Präfix /api vor der Weiterleitung an die lokale Rust-API.

Für den Test eine leere temporäre Datenbank migrieren, dort per ppc-admin einrichten probe Testkonto das erste Konto erstellen und nur diese Testinstanz mit RP-ID admin.example.test und Origin https://admin.example.test über einen SSH-Tunnel an 127.0.0.1:19865 bereitstellen. Einrichtungscode ausschließlich über die Prozessvariable SHOPLAB_PROBE zuführen. Mit Edge und playwright-core im Node-Suchpfad node betrieb/admin/test.cjs ausführen. Anschließend Tunnel und Testinstanz beenden und die Wegwerfdatenbank entfernen.

Der Test stellt die Browser-Origin über Playwright bereit. Ein virtueller CTAP2-Schlüssel registriert sich und meldet das Testkonto an. Die echte API prüft die Anmeldung. Der Test liest die Kontostufe und meldet die Sitzung ab. Browser-Speicher bleibt leer. Die Probe belegt weder echte Hardware noch die Absicherung einer produktiven Admin-Origin. Die echte Hardware muss bei der persönlichen Einrichtung geprüft werden.

## Artikelentwürfe

Die Oberfläche benötigt zusätzlich /artikel-v1.csv aus docs/vorlagen und die beiden authentifizierten Endpunkte GET /v1/artikel und POST /v1/artikel/entwurf. Die Liste zeigt maximal 100 aktuelle Artikel einschließlich Brutto-Cent, physischem Bestand ohne Abzug der Reservierungen und Bildanzahl. Kein Upload und keine Preis- oder Lageränderung. Die CSV-Vorschau verarbeitet genau eine Zeile in Stück mit ganzzahligem Steuersatz. Die Quellnummer wird angezeigt, aber noch nicht dauerhaft zugeordnet. Deshalb keine Freigabe für Massenimporte. Interne Nummer und vorhandene Stammdaten sind separat vorzugeben. Die Musternummer A001 bleibt gesperrt. Die Speicherung als Entwurf erfordert Stufe 2 und einen Grund. Fachereignis, Admin-Aktion und Anlage laufen in derselben Transaktion.

Vor der Browserprobe nur in der leeren Wegwerfdatenbank folgende Teststammdaten anlegen.

```sql
INSERT INTO katalog.hersteller (id,name,land) VALUES ('probe','Probe','AT');
INSERT INTO katalog.artikelgruppe (id,name,aufschlag_bp,mindestaufschlag_bp)
VALUES ('kabel','Kabel',2000,500);
```

Die Browserprobe testet zusätzlich die schreibfreie Vorschau, die Ablehnung der Musternummer und mehrerer Zeilen, Rollback bei fehlendem Grund, einmalige Anlage, Dublette und Sitzungsende. Die CSV-Datei wird separat auf dem internen Host ausgeliefert.
