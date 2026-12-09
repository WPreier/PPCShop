# Täglicher Siegellauf einrichten

Bezug: ShopPlan Kap. 06 (Ebene 3 „Siegel und externe Ablage“, „Öffentliche Siegel“), Kap. 16 (Betrieb).

## Was der Lauf tut

`betrieb/siegel-taeglich.sh` läuft jeden Tag um 02:15 Wiener Zeit (`betrieb/systemd/ppc-siegel.timer`):

1. `ppc-ledger siegeln` versiegelt alle Ereignisse seit dem letzten Siegel und schreibt `siegel/siegel-NNNNNN.json`.
2. `ppc-ledger siegel-export` schreibt fehlende Dateien nach (falls ein früherer Lauf nach dem Ablegen abgebrochen ist).
3. `ppc-ledger siegel-seite` erzeugt `index.html`, die öffentliche Seite `/siegel/`.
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

## Noch nicht enthalten

* Der Signierdienst läuft noch im Prozess von `ppc-ledger` (Bibliothek `ppc-signer`), der geheime Schlüssel liegt also auf der App-VM. Mit der eigenen Signier-VM (HMAC-Anfragen, Clevis/Tang, O-32) fällt `PPC_SIGNER_SCHLUESSEL` weg.
* WORM-Ablage (O-09): sobald der Objektspeicher steht, legt der Lauf die Datei dort ab und bucht `ppc-ledger veroeffentlicht <datei> worm <ziel>`.
* Qualifizierter eIDAS-Zeitstempel (V-39).
* Die Seite `www.ppcshop.online/siegel/` liefert der erste sedat-Dienst aus (Woche 5); bis dahin ist sie im Repository `ppcshop-siegel` lesbar.
