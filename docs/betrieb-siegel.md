# Täglicher Siegellauf einrichten

Bezug: ShopPlan Kap. 06 (Ebene 3 „Siegel und externe Ablage“, „Öffentliche Siegel“), Kap. 16 (Betrieb).

## Was der Lauf tut

`betrieb/siegel-taeglich.sh` läuft jeden Tag um 02:15 Wiener Zeit (`betrieb/systemd/ppc-siegel.timer`):

1. `ppc-ledger siegeln` versiegelt alle Ereignisse seit dem letzten Siegel und schreibt `siegel/siegel-NNNNNN.json`.
2. `ppc-ledger siegel-export` schreibt fehlende Dateien nach (falls ein früherer Lauf nach dem Ablegen abgebrochen ist).
3. `ppc-ledger siegel-seite` erzeugt die öffentliche Seite `/siegel/`: `index.html` auf Deutsch und je weitere Sprache `index.<code>.html` ([Sprachen](sprachen.md)).
4. Neue Dateien werden als Commit in das öffentliche Repository `ppcshop-siegel` gestellt und gepusht.
5. Erst wenn der Commit beim Server liegt, bucht `ppc-ledger veroeffentlicht` je Siegel das Ereignis SIEGEL_VEROEFFENTLICHT mit dem Commit, der die Datei hinzugefügt hat, und legt eine Zeile in `journal.export` ab.

Jeder Schritt ist wiederholbar. Fällt ein Lauf aus (Server aus, GitHub nicht erreichbar), holt der nächste ihn nach; `Persistent=true` startet einen verpassten Lauf nach dem Hochfahren. Gebucht wird nichts doppelt.

## Einrichtung auf der App-VM

| Schritt | Befehl bzw. Inhalt |
|---|---|
| Benutzer | `useradd --system --home /var/lib/ppcshop ppc-ledger` |
| Ordner | `/var/lib/ppcshop/siegel` (Klon von `ppcshop-siegel`) und `/var/lib/ppcshop/signer` (Zustand des Signierdienstes), beide Eigentümer `ppc-ledger`, Rechte 0700 |
| Klon | `git clone git@github.com:WPreier/ppcshop-siegel.git /var/lib/ppcshop/siegel`, dazu `git config user.name "PPCShop Siegel"` und `user.email`; Schreibzugang über einen Deploy-Key nur für dieses Repository |
| Öffentliche Schlüssel | `schluessel/<id>.oeffentlich.json` einmal von Hand in das Repository legen (sie stehen auch im BuErf-Paket) |
| Umgebung | `/etc/ppcshop/siegel.env` (Rechte 0600): `PPC_SIEGEL_REPO=/var/lib/ppcshop/siegel`, `PPC_DATABASE_URL` (Rolle `ppc_ledger`), `PPC_DATABASE_CA`, `PPC_SIGNER_SCHLUESSEL`, `PPC_SIGNER_ZUSTAND=/var/lib/ppcshop/signer` |
| Einheiten | `betrieb/systemd/ppc-siegel.service` und `.timer` nach `/etc/systemd/system/`, dann `systemctl enable --now ppc-siegel.timer` |
| Prüfen | `systemctl start ppc-siegel.service`, danach `journalctl -u ppc-siegel` und `systemctl list-timers ppc-siegel.timer` |

Die Einheit ist gehärtet (`ProtectSystem=strict`, keine Rechte, nur die zwei Ordner beschreibbar).

## Signier-VM (O-32, Vertrag SD-01)

| Schritt | Befehl / Inhalt |
|---|---|
| Benutzer | `useradd --system --home /var/lib/ppcshop ppc-signer` |
| Schlüssel | `ppc-signer schluessel-erzeugen journal-2027-1 journal /root/neu`, dann `clevis encrypt sss '{"t":1,"pins":{"tang":[{"url":"http://tang-a.admin"},{"url":"http://tang-b.admin"}]}}' < /root/neu/journal-2027-1.geheim.json > /etc/ppcshop/signer/journal.geheim.json.jwe`; Klartext mit `shred` löschen, Papierkopie der Passphrase-Variante als Rückfall |
| Clients | `ppc-signer geheimnis` erzeugt ein Geheimnis (hex, 32 Bytes); `/etc/ppcshop/signer/clients.json` = `{"clients":[{"id":"ppc-ledger","geheimnis_hex":"…","zwecke":["journal"]}]}` (Rechte 0600, Eigentümer `ppc-signer`) |
| Netz | Dienst lauscht nur im Admin-Netz; nftables lässt nur die App-VM auf den Port; TLS davor (sedat oder TLS im Dienst) folgt mit Woche 5 |
| Einheit | `betrieb/systemd/ppc-signer.service`, `systemctl enable --now ppc-signer` |
| App-VM | in `/etc/ppcshop/siegel.env`: `PPC_SIGNER_URL`, `PPC_SIGNER_CLIENT=ppc-ledger`, `PPC_SIGNER_GEHEIMNIS=/etc/ppcshop/signer.geheim` (Datei mit hex), `PPC_SIGNER_OEFFENTLICH=/etc/ppcshop/journal-2027-1.oeffentlich.json`; `PPC_SIGNER_SCHLUESSEL` und `PPC_SIGNER_ZUSTAND` entfallen |

## Zeitstempel und WORM

| Dienst | Umgebung in `siegel.env` | Vertrag |
|---|---|---|
| Zeitstempel (V-39) | `PPC_TSA_URL`, `PPC_TSA_ANKER` (PEM der Anbieter-CA), optional `PPC_TSA_CA` | [SD-02](schnittstellen/zeitstempel.md) |
| WORM (O-09) | `PPC_WORM_ENDPUNKT`, `PPC_WORM_REGION`, `PPC_WORM_BUCKET`, `PPC_WORM_SCHLUESSEL_ID`, `PPC_WORM_GEHEIMNIS` (Datei), optional `PPC_WORM_CA` | [SD-03](schnittstellen/worm.md) |

`siegel-taeglich.sh` holt den Zeitstempel, wenn `PPC_TSA_URL` gesetzt ist, und legt im WORM ab, wenn `PPC_WORM_ENDPUNKT` gesetzt ist. Bis die Anbieter feststehen, bleiben beide leer.

## Noch nicht enthalten

* Verträge mit den echten Anbietern (V-39 Zeitstempel, O-09 Objektspeicher); bis dahin sind die ShopTest-Simulatoren die Gegenseite.
* TLS zum Signierdienst.
* Die Seite `www.ppcshop.at/siegel/` liefert der erste sedat-Dienst aus (Woche 5); bis dahin ist sie im Repository `ppcshop-siegel` lesbar.

<!-- Co-author: OpenAI Codex -->
