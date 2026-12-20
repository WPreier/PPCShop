> English machine translation for review · Co-author OpenAI Codex · [German source](../../docs/console.md)

# ShopLab · Server console 0.8.11

Co-author OpenAI Codex · 20.12.2026

## Access

Log on to the server as root on an active Linux text console. SSH, pseudoterminals, redirected input and output as well as background jobs are rejected. Work on ppclmt2 with the following call. The function applies to this shell.

```sh
shopctl() { runuser -u shopdeploy -- env HOME=/home/shopdeploy /home/shopdeploy/shoplab/bin/shopctl "$@"; }
shopctl --help
shopctl users
shopctl keys
shopctl issue wolfgang --device-bound --reason "Idem Key"
```

Enter the identification number as confirmation. Use the uniquely displayed code within 15 minutes in the internal administration under "Set up passkey". The browser binds exactly one key. For iCloud the option `--device-bound` omitting. If a new code is used, the old one will be invalidated for this account. The verification of the backup flag alone does not prove any hardware origin.

## Accounts

```sh
shopctl create anna --name "Anna Beispiel" --level 1 --reason "New colleague"
shopctl edit anna --name "Anna Beispiel" --level 2 --reason "Catalogue"
shopctl lock anna --reason "Investigation"
shopctl unlock anna --reason "Identity verified"
shopctl revoke anna FINGERPRINT --reason "Lost device"
shopctl reset anna --reason "Replace all keys"
shopctl delete anna --reason "Offboarding"
```

Just examples. Do not change real accounts for test purposes. `create` I'm gonna write a code. `revoke` requires the complete fingerprint from `keys`. `reset` Recalls all passkeys, then if necessary `issue`. There is no separate TOTP procedure yet. `delete` permanently lock and replace the display name. The identification, revocation and test track are retained. Changes except code output terminate sessions and discard open codes and challenges. No last access will be restored automatically.

## Monitoring

`access`, `failures`, `sessions`, `activity`, `errors`, `alerts` show login events, rejections, sessions, console actions, service warnings and escalations. The source address can be the internal proxy. Rejections are evidence of a burglary.

Three consecutive mistrials lock ten minutes. Success only resets the wrong attempts. The tenth barrier remains. Manual unlock resets both counters. The table admin.alert holds two independent dispatches. The shoplab-alerts timer runs minutely. Internal SMTP over 192.168.191.215 port 25 to helpdesk@ppc.at is unencrypted. No secrets in the text. For the ticket API, the protected file ~/shoplab/secrets/ticket.env requires the variables SHOPLAB_TICKET_HOST (HTTPS hostname), SHOPLAB_TICKET_CUSTOMER and SHOPLAB_TICKET_SECRET. Without this information, the ticket remains open. The shipping mark means acceptance by the service, no confirmation of delivery.

## Operation and limits

`database` shows databases and sizes. `create-db lab_test` creates an empty test database. `backup` creates a compressed dump with content check. This does not replace a re-test. `optimize` Execute VACUUM ANALYZE. `certificates` displays certificate data, `files` the published files. No free SQL commands. The console needs the local Podman context of the operator. A system administrator with access to podman or database secrets can bypass the application. For stronger separation, deployment, database ownership and console account must be separated.

English commands for ppc-core from 0.8.11 with unchanged data contract

```text
migrate  rollback  export-journal  calculate-prices  price-deadlines
expire-reservations  open-items  create-document  archive-documents  task-types
```

Previous commands remain valid for existing jobs. Database repair and removal, general master data changes, file and certificate changes require own verified specialist operations.

## CSV Work Area and Maintenance

The ten profiles are called customer's, addresses, products, suppliers, stock, inventory, balances, prices, contracts and payments. The console reads and writes only simple filenames in ~/shoplab/exchange. The folder is private. The example checks records structurally. Replace pattern lines before import. The processing only changes the design, never booked business data.

```sh
shopctl template customers sample.csv
shopctl validate customers customers.csv
shopctl import customers customers.csv
shopctl rows customers
shopctl edit-row customers 1 firma "Beispiel GmbH"
shopctl export customers checked.csv
shopctl delete-row customers 1
```

`check-db` calls pg_amcheck. Only after professional examination and securing can `reindex-db` Renew indices incidentally. No automatic repair of faulty business data. `clone-db lab_copy` copies the database to a new local test database. `verify-backup lab_restore DATEI` Checks the checksum of a backup generated with this version and restores it in a new database. Test copies also contain personal data and must be protected.

`check-cert shop` and `check-cert admin` Check chain, name, key assignment, file rights and residual runtime. `check-file www index.html` shows size and checksum. `export-file admin-web admin.js` creates a copy in the workspace. Images and PDF files are checked only on the basis of the file start. No release for publication.

## Acceptance checks before deployment

The CLI is tested on the Linux text console. Calling via SSH and forwarding to files must be rejected. Create a test user, redeem the code exactly once, add a second key and revoke the first one. Lock the access and check an existing session. Unlock it after identity check. Use only one disposable database and simulated notification services for automated tests.

## Additional English commands

```text
ppc-ledger seal <directory> | export-seals <directory> | seal-page <directory> <index.html> | published <file> <siegel_repo|worm> <target> | timestamp <directory> | store-worm <directory>
ppc-signer generate-key <id> <purpose> <directory> | seal <key.json> <state> | serve <address> <clients.json> <state> <key.json>... | secret
ppc-feed import <supplier> <file> | --version
ppc-verify vectors <file.json> | chain <export.jsonl> | seals <directory> <export.jsonl> <key.json>...
```
