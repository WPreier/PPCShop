# ShopLab · Local operator console 0.8.13

Co-author OpenAI Codex · 20 December 2026 · [Deutsch](../../docs/console.md)

## Local access

Sign in as an administrator locally or via SSH with a terminal. Use an interactive root shell for the examples, e.g. `sudo -i`. The console checks the Linux audit login UID, the switch to the service account, the controlling terminal, foreground group and all three standard streams. Direct service account logins, unset login UIDs, redirection and background jobs are rejected. Confirm each operation interactively. A terminal alone cannot prove human presence.

```sh
shopctl() { runuser -u shopdeploy -- env HOME=/home/shopdeploy /home/shopdeploy/shoplab/bin/shopctl "$@"; }
shopctl --help
shopctl users
shopctl keys
shopctl issue wolfgang --device-bound --reason "Idem Key"
```

Check the account ID and type it again to confirm. Within 15 minutes, open the internal administration page and select **Set up a passkey**. Enter the single-use code and a key label. The browser binds one credential to the account that the operator selected. A new code invalidates any earlier code for that account. Omit `--device-bound` for iCloud. The backup eligibility flag alone does not establish hardware provenance.

## Account lifecycle

Use disposable accounts for acceptance tests. The following commands illustrate separate operations.

```sh
shopctl create anna --name "Anna Beispiel" --level 1 --reason "New colleague"
shopctl edit anna --name "Anna Beispiel" --level 2 --reason "Catalogue"
shopctl lock anna --reason "Investigation"
shopctl unlock anna --reason "Identity verified"
shopctl revoke anna FINGERPRINT --reason "Lost device"
shopctl reset anna --reason "Replace all keys"
shopctl delete anna --reason "Offboarding"
```

- `create` also issues a registration code. Assign the lowest level the person needs.
- `revoke` requires the full fingerprint from `keys`. It affects one passkey.
- `reset` revokes all passkeys. Use `issue` to enroll a replacement. There is no separate TOTP factor.
- `delete` permanently disables the account and replaces its display name. The identifier and audit history remain.
- Changes to existing accounts other than code issuance end current sessions and invalidate pending codes and challenges. The application does not automatically restore the last account.

## Monitoring and response

Run `access`, `failures`, `sessions`, `activity`, `errors` and `alerts` to inspect sign-ins, rejections, session history, console changes, service warnings and escalations. The address may identify the internal proxy. Failed sign-ins alone do not prove an intrusion.

Three consecutive failed attempts attributed to an account trigger a ten-minute lock. A successful sign-in clears the failure count but preserves the number of lock cycles. The tenth lock requires manual intervention. Verify identity before using `unlock`, which clears both counters.

The shoplab-alerts timer runs every minute. Mail and ticket acceptance are tracked separately in admin.alert. SMTP to 192.168.191.215 port 25 is unencrypted. Use helpdesk@ppc.at and never include secrets. Set SHOPLAB_TICKET_HOST (HTTPS host), SHOPLAB_TICKET_CUSTOMER and SHOPLAB_TICKET_SECRET in the protected file ~/shoplab/secrets/ticket.env. Until configured, tickets stay pending. SMTP acceptance does not prove delivery.

## Database operations

- `database` lists databases and sizes. `create-db lab_test` creates an empty test database.
- `backup` creates a compressed dump and checksum. Listing the archive is only a preliminary check.
- `verify-backup lab_restore FILE` checks the digest and restores a backup created by this version to a new database. `clone-db lab_copy` copies the current database into a new one. Protect the copies as carefully as the original.
- `check-db` runs pg_amcheck. `optimize` runs VACUUM ANALYZE. After review and backup, `reindex-db` can rebuild indexes concurrently. None of these operations repairs incorrect business records.
- There is no free-form SQL prompt. The application requires access to the operator's Podman context. An administrator with database credentials or control of Podman can bypass the application. Stronger isolation requires separate deployment, database and console accounts.

## CSV staging

The profiles are customers, addresses, products, suppliers, stock, inventory, balances, prices, contracts and payments. Work in the private directory ~/shoplab/exchange. Pass a filename without directory components. Replace the sample rows before importing. Validation checks the structure. Edits affect only a draft and never post business transactions.

```sh
shopctl template customers sample.csv
shopctl validate customers customers.csv
shopctl import customers customers.csv
shopctl rows customers
shopctl edit-row customers 1 firma "Beispiel GmbH"
shopctl export customers checked.csv
shopctl delete-row customers 1
```

## Certificates and content

`certificates` prints certificate metadata. `check-cert shop` and `check-cert admin` verify the chain, hostname, matching key, permissions and remaining validity. `files` lists published files. `check-file www index.html` reports size and digest. `export-file admin-web admin.js` saves a copy in the exchange directory. Checking a PDF or image header is not sufficient to approve publication. Certificate replacement, publishing files, moving the live database and posting arbitrary master data require separate operations.

## Acceptance checks

Test locally and with SSH terminal allocation. Commands without a terminal and redirected output must fail. Create a test account, redeem its code once, register a second key and revoke the first. Lock the account and verify that an existing session terminates. Verify identity before unlocking. Use an isolated database and simulated notification endpoints for automated tests.

## English system commands

Existing scripts can continue using legacy aliases. The initial local setup command is `ppc-admin bootstrap`. Run the HTTP service with `ppc-admin serve`.

```text
ppc-core migrate | rollback | export-journal | calculate-prices | price-deadlines
ppc-core expire-reservations | expire-orders | check-evidence | open-items | create-document | archive-documents | task-types
ppc-core send-tickets | receive-tickets | check-ticket-system
ppc-ledger seal <directory> | export-seals <directory> | seal-page <directory> <index.html> | published <file> <siegel_repo|worm> <target> | timestamp <directory> | store-worm <directory>
ppc-signer generate-key <id> <purpose> <directory> | seal <key.json> <state> | serve <address> <clients.json> <state> <key.json>... | secret
ppc-feed import <supplier> <file> | --version
ppc-verify vectors <file.json> | chain <export.jsonl> | seals <directory> <export.jsonl> <key.json>...
```

## SMTP heartbeat and helpdesk

ShopLab belongs to PPC. Preserve the customer ID as the string `02`. The other mappings are `01` Malama and `03` KMB. The internal server kmbhelp is at 192.168.36.55. Use the documented HTTPS name helpdesk.kmbcloud.at. An invalid certificate or missing partner secret leaves tickets queued.

The user timer `shoplab-heartbeat.timer` checks every five minutes. The service sends another message once 23 hours and 45 minutes have elapsed since SMTP last accepted a submission. Failed attempts are retried on the next run. Check `systemctl --user status shoplab-heartbeat.timer` and `journalctl --user -u shoplab-heartbeat.service` as the service user. The server and SMTP relay must be available.

In the receiving mailbox, match sender shoplab@ppc.at, recipient helpdesk@ppc.at, subject `[ShopLab][PPC-02] SMTP heartbeat` and header `X-PPC-Event: smtp-heartbeat`. Alert after 24 hours without a new message. Deduplicate by Message-ID. This checks only the test mail path.
