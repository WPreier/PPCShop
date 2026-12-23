> English machine translation for review · Co-author OpenAI Codex · [German source](../../docs/betrieb-siegel.md)

# Set up daily seal run

Reference: ShopPlan, chap. 06 (level 3 "Seal and external storage", "Public seals"), chap. 16 (operation).

## What the Run does

`betrieb/siegel-taeglich.sh` runs every day at 02:15 Vienna time (`betrieb/systemd/ppc-siegel.timer`):

1. `ppc-ledger siegeln` seal all events since the last seal and write `siegel/siegel-NNNNNN.json`.
2. `ppc-ledger siegel-export` Rewrite missing files (if an earlier run after dropping is aborted).
3. `ppc-ledger siegel-seite` creates the public page `/siegel/`: `index.html` in German and `index.<code>.html` for each further language ([Languages](sprachen.md)).
4. New files are used as a commit to the public repository `ppcshop-siegel` and punched.
5. Only when the commit is on the server, book `ppc-ledger veroeffentlicht` each seal the event SIEGEL_RELECT with the commit that added the file and places a line in `journal.export` ab.

Every step is repeatable. If one run fails (server fails, GitHub is not accessible), the next one will catch up with it; `Persistent=true` starts a missed run after the start up. Nothing doubles the book.

## Setup on the app VM

| Step | ==References== Contents |
|---|---|
| User | `useradd --system --home /var/lib/ppcshop ppc-ledger` |
| Folder | `/var/lib/ppcshop/siegel` (clon of `ppcshop-siegel`) and `/var/lib/ppcshop/signer` (State of Signing Service), both owners `ppc-ledger`, Rights 0700 |
| Clone | `git clone git@github.com:WPreier/ppcshop-siegel.git /var/lib/ppcshop/siegel`, and `git config user.name "PPCShop Siegel"` and `user.email`; Write access via a deployment key only for this repository |
| Public keys | `schluessel/<id>.oeffentlich.json` once manually put into the repository (they are also in the BuErf package) |
| Environment | `/etc/ppcshop/siegel.env` (Right 0600): `PPC_SIEGEL_REPO=/var/lib/ppcshop/siegel`, `PPC_DATABASE_URL` (Role `ppc_ledger`), `PPC_DATABASE_CA`, `PPC_SIGNER_SCHLUESSEL`, `PPC_SIGNER_ZUSTAND=/var/lib/ppcshop/signer` |
| Units | `betrieb/systemd/ppc-siegel.service` and `.timer` after `/etc/systemd/system/`, then `systemctl enable --now ppc-siegel.timer` |
| Check | `systemctl start ppc-siegel.service`, after that `journalctl -u ppc-siegel` and `systemctl list-timers ppc-siegel.timer` |

The unit is hardened (`ProtectSystem=strict`, no rights, only the two folders can be written).

## Signing VM (O-32, contract SD-01)

| Step | Command / Contents |
|---|---|
| User | `useradd --system --home /var/lib/ppcshop ppc-signer` |
| Key | `ppc-signer schluessel-erzeugen journal-2027-1 journal /root/neu`, then `clevis encrypt sss '{"t":1,"pins":{"tang":[{"url":"http://tang-a.admin"},{"url":"http://tang-b.admin"}]}}' < /root/neu/journal-2027-1.geheim.json > /etc/ppcshop/signer/journal.geheim.json.jwe`; plain text with `shred` delete, paper copy of the passphrase variant as relapse |
| Clients | `ppc-signer geheimnis` creates a secret (hex, 32 bytes); `/etc/ppcshop/signer/clients.json` = `{"clients":[{"id":"ppc-ledger","geheimnis_hex":"…","zwecke":["journal"]}]}` (Rights 0600, owner `ppc-signer`) |
| Network | Service only listens on the admin network; nftables only lets the app VM to the port; TLS before (sedat or TLS in service) follows with week 5 |
| Unit | `betrieb/systemd/ppc-signer.service`, `systemctl enable --now ppc-signer` |
| App-VM | in `/etc/ppcshop/siegel.env`: `PPC_SIGNER_URL`, `PPC_SIGNER_CLIENT=ppc-ledger`, `PPC_SIGNER_GEHEIMNIS=/etc/ppcshop/signer.geheim` (file with hex), `PPC_SIGNER_OEFFENTLICH=/etc/ppcshop/journal-2027-1.oeffentlich.json`; `PPC_SIGNER_SCHLUESSEL` and `PPC_SIGNER_ZUSTAND` Not applicable |

## Time stamp and WORM

| Service | Environment in `siegel.env` | Contract |
|---|---|---|
| Time stamp (V-39) | `PPC_TSA_URL`, `PPC_TSA_ANKER` (PEM of the provider CA), optional `PPC_TSA_CA` | [SD-02](schnittstellen/zeitstempel.md) |
| WORM (O-09) | `PPC_WORM_ENDPUNKT`, `PPC_WORM_REGION`, `PPC_WORM_BUCKET`, `PPC_WORM_SCHLUESSEL_ID`, `PPC_WORM_GEHEIMNIS` (file), optional `PPC_WORM_CA` | [SD-03](schnittstellen/worm.md) |

`siegel-taeglich.sh` fetches the time stamp if: `PPC_TSA_URL` and leaves in the WORLD when `PPC_WORM_ENDPUNKT` ==References== Until the providers are established, both remain empty.

## Not yet included

* Contracts with the real suppliers (V-39 timestamp, O-09 object storage); until then, the ShopTest simulators are the opposite side.
* TLS to signage.
* Page `www.ppcshop.at/siegel/` delivers the first sedat service (week 5); until then it is in the repository `ppcshop-siegel` Readable.
