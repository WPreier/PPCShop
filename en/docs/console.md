# ShopLab · Local operator console 0.8.12

Co-author OpenAI Codex · 20 December 2026 · [Deutsch](../../docs/console.md)

## Local access

On ppclmt2, sign in as root at the active Linux virtual console. The application rejects SSH, pseudo-terminals, redirected streams and background jobs. Define the following helper for the current shell.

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

Test at a physical Linux console. SSH and redirected output must fail. Create a test account, redeem its code once, register a second key and revoke the first. Lock the account and verify that an existing session terminates. Verify identity before unlocking. Use an isolated database and simulated notification endpoints for automated tests.

## English system commands

Existing scripts can continue using legacy aliases. The initial local setup command is `ppc-admin bootstrap`. Run the HTTP service with `ppc-admin serve`.

```text
ppc-core migrate | rollback | export-journal | calculate-prices | price-deadlines
ppc-core expire-reservations | open-items | create-document | archive-documents | task-types
ppc-ledger seal <directory> | export-seals <directory> | seal-page <directory> <index.html> | published <file> <siegel_repo|worm> <target> | timestamp <directory> | store-worm <directory>
ppc-signer generate-key <id> <purpose> <directory> | seal <key.json> <state> | serve <address> <clients.json> <state> <key.json>... | secret
ppc-feed import <supplier> <file> | --version
ppc-verify vectors <file.json> | chain <export.jsonl> | seals <directory> <export.jsonl> <key.json>...
```
