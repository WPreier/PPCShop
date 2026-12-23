> English version · [German source](../../docs/betrieb-siegel.md)

# Setting up the daily seal run

Reference: ShopPlan ch. 06 (level 3 "Seals and external storage", "Public seals"), ch. 16 (operation).

## What the run does

`betrieb/siegel-taeglich.sh` runs every day at 02:15 Vienna time (`betrieb/systemd/ppc-siegel.timer`):

1. `ppc-ledger siegeln` seals all events since the last seal and writes `seal/seal-NNNNNN.json`.
2. `ppc-ledger siegel-export` writes missing files (if an earlier run stopped after storing the seal).
3. `ppc-ledger siegel-seite` generates the public page `/seal/`: `index.html` in German and `index.<code>.html` for each further language ([Languages](sprachen.md)).
4. New files are committed to the public repository `ppcshop-seal` and pushed.
5. Only when the commit has reached the server does `ppc-ledger veroeffentlicht` record the event SIEGEL_VEROEFFENTLICHT for each seal, with the commit that added the file, and store a row in `journal.export`.

Every step can be repeated. If a run is missed (server off, GitHub not reachable), the next one catches up. `Persistent=true` starts a missed run after the server has booted. Nothing is recorded twice.

## Setup on the app VM

| Step | Command or content |
|---|---|
| User | `useradd --system --home /var/lib/ppcshop ppc-ledger` |
| Folders | `/var/lib/ppcshop/seal` (clone of `ppcshop-seal`) and `/var/lib/ppcshop/signer` (state of the signing service), both owned by `ppc-ledger`, mode 0700 |
| Clone | `git clone git@github.com:WPreier/ppcshop-seal.git /var/lib/ppcshop/seal`, then `git config user.name "PPCShop Siegel"` and `user.email`; write access through a deploy key for this repository only |
| Public keys | Put `schluessel/<id>.oeffentlich.json` into the repository once by hand (they are also in the BuErf package) |
| Environment | `/etc/ppcshop/siegel.env` (mode 0600): `PPC_SIEGEL_REPO=/var/lib/ppcshop/seal`, `PPC_DATABASE_URL` (role `ppc_ledger`), `PPC_DATABASE_CA`, `PPC_SIGNER_SCHLUESSEL`, `PPC_SIGNER_ZUSTAND=/var/lib/ppcshop/signer` |
| Units | Copy `betrieb/systemd/ppc-siegel.service` and `.timer` to `/etc/systemd/system/`, then `systemctl enable --now ppc-siegel.timer` |
| Check | `systemctl start ppc-siegel.service`, then `journalctl -u ppc-siegel` and `systemctl list-timers ppc-siegel.timer` |

The unit is hardened (`ProtectSystem=strict`, no privileges, only the two folders are writable).

## Signing VM (O-32, contract SD-01)

| Step | Command / content |
|---|---|
| User | `useradd --system --home /var/lib/ppcshop ppc-signer` |
| Keys | `ppc-signer schluessel-erzeugen journal-2027-1 journal /root/neu`, then `clevis encrypt sss '{"t":1,"pins":{"tang":[{"url":"http://tang-a.admin"},{"url":"http://tang-b.admin"}]}}' < /root/neu/journal-2027-1.geheim.json > /etc/ppcshop/signer/journal.geheim.json.jwe`; delete the plain text with `shred`, keep a paper copy of the passphrase variant as a fallback |
| Clients | `ppc-signer geheimnis` creates a secret (hex, 32 bytes); `/etc/ppcshop/signer/clients.json` = `{"clients":[{"id":"ppc-ledger","geheimnis_hex":"…","zwecke":["journal"]}]}` (mode 0600, owner `ppc-signer`) |
| Network | The service listens only in the admin network; nftables lets only the app VM reach the port; TLS in front of it (sedat or TLS in the service) follows in week 5 |
| Unit | `betrieb/systemd/ppc-signer.service`, `systemctl enable --now ppc-signer` |
| App VM | in `/etc/ppcshop/siegel.env`: `PPC_SIGNER_URL`, `PPC_SIGNER_CLIENT=ppc-ledger`, `PPC_SIGNER_GEHEIMNIS=/etc/ppcshop/signer.geheim` (file with hex), `PPC_SIGNER_OEFFENTLICH=/etc/ppcshop/journal-2027-1.oeffentlich.json`; `PPC_SIGNER_SCHLUESSEL` and `PPC_SIGNER_ZUSTAND` are then not needed |

## Timestamps and WORM

| Service | Environment in `siegel.env` | Contract |
|---|---|---|
| Timestamp (V-39) | `PPC_TSA_URL`, `PPC_TSA_ANKER` (PEM of the provider CA), optional `PPC_TSA_CA` | [SD-02](schnittstellen/zeitstempel.md) |
| WORM (O-09) | `PPC_WORM_ENDPUNKT`, `PPC_WORM_REGION`, `PPC_WORM_BUCKET`, `PPC_WORM_SCHLUESSEL_ID`, `PPC_WORM_GEHEIMNIS` (file), optional `PPC_WORM_CA` | [SD-03](schnittstellen/worm.md) |

`siegel-taeglich.sh` fetches the timestamp if `PPC_TSA_URL` is set, and stores to WORM if `PPC_WORM_ENDPUNKT` is set. Both stay empty until the providers have been chosen.

## Not included yet

* Contracts with the real providers (V-39 timestamp, O-09 object storage); until then the ShopTest simulators are the other side.
* TLS to the signing service.
* The page `www.ppcshop.at/seal/` will be served by the first sedat service (week 5); until then it can be read in the repository `ppcshop-seal`.

<!-- Co-author: OpenAI Codex -->
