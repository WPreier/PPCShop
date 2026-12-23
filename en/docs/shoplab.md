> English version · [German source](../../docs/shoplab.md)

# ShopLab · Test installation as of 21.12.2026

Co-author: OpenAI Codex

Debian 13, user shopdeploy, directory ~/shoplab. The existing services BMDHelp and Ollama stay separate. For test data only. HTTPS on the LAN address. Forwarding through the public IP was checked from the workstation. No production orders.

| Service | Version | Internal function |
|---|---|---|
| shoplab-sedat | 3755b5f | TLS 18443 · /account → 18096 (PROXY off) · / → 19080 (PROXY v2) |
| shoplab-portal | 0.8.32 | 127.0.0.1:18096 · ppc_portal |
| shoplab-seda | 06f97c3 | 19080, static test page from www, PROXY v2 mandatory. |
| shoplab-mcon | 66e6e14 | 18687 API, 18688 administration. Discard only, test UI off, no real delivery. |
| shoplab-db | PostgreSQL 18.7 | Rootless Quadlet without network, private socket under run/pg, SCRAM. |
| shoplab-admin | 0.8.32 | 127.0.0.1:18095 · ppc_core · admin.shoplab.ppc.at:19443 |

SeDat binds TLS to 192.168.191.130:18443. The other ShopLab TCP services stay on loopback. This does not protect against other local processes. The four user units run under the same UID, PostgreSQL runs in a container. Separate users and secrets before using real data. Do not run the debug builds publicly. During the server build of SeDat, Cargo added the dependency aws-lc-rs to Cargo.lock. The original is at sources/lock.orig. Repeat the lockfile comparison in the source project before release.

## Checks as shopdeploy

```sh
cd ~/shoplab
systemctl --user is-active shoplab-{db,admin,mcon,seda,sedat}
ss -ltn
curl --noproxy '*' --resolve shoplab.ppc.at:18443:192.168.191.130 https://shoplab.ppc.at:18443/
curl -fsS http://127.0.0.1:18095/v1/gesund
python3 bin/mailtest.py
```

The mail probe from betrieb/shoplab-mcon.py creates a test message and checks signature version, acceptance, repetition and conflict. The secret is in secrets/mcon.yaml. No keys in Git or Drive. On 18.12. 16 journal tests passed and the ten migrations were repeatable. HTTPS returned 200, a different host 421, a direct backend request and both API paths through SeDat 403. The restart of the four application services was checked. No complete host restart. The local configuration archive under backup contains no keys and no data.

The local dump backup/shoplab-20261218.dump was restored into the separate database shoplab_restore_20261218. All ten migration entries were present. Both databases are in the same cluster, so the backup does not yet protect against a failure of the host.

## Installing a new version

Author: Claude on behalf of Wolfgang Preier, 23.12.2026. Everything as `shopdeploy` in `~/shoplab`. `NNNN` stands for the version without dots, so `0832` for 0.8.32.

| From the repository | On the server |
|---|---|
| `ppc-admin`, `ppc-core` (built on the server) | `bin/admin-NNNN`, `bin/core-NNNN` |
| `betrieb/shoplab/{index.html,sprachen.js,lab.js,portal.js}` | web root of the shop `www` |
| `betrieb/admin/{index.html,sprachen.js,admin.js}`, `docs/vorlagen/artikel-v1.csv` | web root of the administration `admin-web` |
| `betrieb/admin/publish_catalog.py` | `bin/publish_catalog.py` |
| `betrieb/shoplab-portal.service`, `betrieb/admin/shoplab-probes.service` | user units of `shopdeploy` |

1. Create the source of the approved commit with `git -c core.autocrlf=false archive` and transfer it to `releases/<Commit>`. There is no Git checkout on the server. Build there with the paths below and store the programs in `bin` under the new names. The old programs stay in place. Leave out `--offline` only if a new third-party dependency has been added.
2. Create a folder for the running version under `backup`. Save the web roots, the units including their drop-ins (`*.service.d`) and `publish_catalog.py` there and prepare a rollback script. Back up the database with `pg_dump -Fc` through `podman exec` in the container `shoplab-db` and check the dump with `pg_restore -l`. `shopctl backup` requires an interactive terminal and does not work in a script.
3. Check whether migrations have been added since the running version: `git diff --stat <alter Commit>..<neuer Commit> -- migrationen` (old commit, new commit). Only then run `core-NNNN migrieren` with the new program.
4. `systemctl --user stop shoplab-probes.timer`, so that `publish_catalog.py` does not run in the middle of the exchange. Replace the files and units. For `shoplab-admin` the program name is in `~/.config/systemd/user/shoplab-admin.service.d/console.conf`. This file is not in the repository and is changed by hand. Do not overwrite `catalog.json` in the web root, this file is generated on the server.
5. `systemctl --user daemon-reload`, then `systemctl --user restart shoplab-admin shoplab-portal shoplab-seda shoplab-internal-seda`.
6. Check: `curl -fsS http://127.0.0.1:18095/v1/gesund` reports the new version. `systemctl --user start shoplab-probes.service` runs without errors. Then `systemctl --user start shoplab-probes.timer`. Open the shop and the sign-in page in two languages, then sign in once with a passkey.

Build as `shopdeploy` in the source folder. From a root session `podman exec` fails with `runuser`; start the script with `systemd-run` there.

```sh
# as shopdeploy
export RUSTUP_HOME=~/shoplab/rustup CARGO_HOME=~/shoplab/cargo CARGO_TARGET_DIR=~/shoplab/dev-admin/target
~/shoplab/cargo/bin/cargo build --release --locked --offline -p ppc-core -p ppc-admin

# as root
systemd-run --machine=shopdeploy@.host --user --pipe --wait --collect -q /usr/bin/bash <Skript>
```

An example is `~/shoplab/releases/deploy-0832.sh` on the server, which was used to install 0.8.32 on 23.12.2026.

Rollback: stop `shoplab-probes.timer`, copy the web roots, the units with their drop-ins and `publish_catalog.py` back from the backup, then `daemon-reload`, restart as above and start the timer again. The database stays as it is as long as no migration has been added.

The version in the addresses `?v=NNNN` in both `index.html` files must change with every version. Otherwise browsers show old scripts from their cache.

## TLS and external forwarding

SeDat loads fullchain.pem and privkey.pem from ~/shoplab/secrets/tls/le-20261220/ with mode 0600. No keys in Git or Drive. The webhook is postponed. Renew manually before 20.03.2027. The daily shoplab-tls-check.timer checks the test page and a remaining validity of at least 30 days. Errors appear in the user journal, there is no external alarm. The timer sends no deliberately wrong host requests, because SeDat would block the checking address.

The router target for public TCP 443 is 192.168.191.130 port 18443. Preserve the source addresses. With internal split DNS, use the high port until local forwarding exists. No forwarding to Seda, M-Con or the administration. Static simulation with six sample products. Visitor service, AP-11/12 delivery, real seals, replication and external recovery are still open.

## ShopLab test catalogue

Co-author: OpenAI Codex. Copy only index.html, sprachen.js, lab.js and portal.js from betrieb/shoplab to ~/shoplab/www. Back up the previous state and restart shoplab-seda. No credentials, no permanent storage and no transmission of orders. The cart lives in the memory of the page. Test prices and tax calculation are for preview only.

Browser test with Edge installed and playwright-core in the Node search path: `node betrieb/shoplab-test.cjs https://shoplab.ppc.at/`. For this URL the test uses the public IP directly, with normal TLS verification. Test separately in the LAN through port 18443. Both ways were checked at the workstation at widths of 390 and 1366 pixels. No independent test from an outside network.

## Internal administration · 0.8.32

Separate listener https://admin.shoplab.ppc.at:19443/ without public forwarding. SeDat checks the source address separately for the user interface and the API. At first the list contains only the workstation. If the address changes, check both entries in conf/admin-sedat.toml. Separate user units shoplab-internal-sedat and shoplab-internal-seda. No test scripts in the web root. The browser calls /api/v1, SeDat removes /api. The Rust API still listens on loopback only. RP ID admin.shoplab.ppc.at and the origin including port 19443 must match.

[Interactive server console, on site or over SSH](console.md) · Co-author OpenAI Codex. The account view in the browser is read-only. Renew both certificates before 20.03.2027. The webhook is postponed.

[AP-11 · Local test receiver and queue](ap11.md)

[AP-12 · Mail test without delivery](ap12.md)

## Product editing and publication · 0.8.32

Co-author OpenAI Codex. PPCShop 0.8.32 introduces a central register of supplier, manufacturer, group, product and customer reference numbers. One primary group determines pricing. Additional memberships and multiple parents enable alternate navigation without duplicating products. Direct customers receive their own numbers.

[Office LAN](https://shoplab.ppc.at:18443/) uses port 18443. Public HTTPS uses port 443.

Co-author OpenAI Codex. Open the [product editor](https://admin.shoplab.ppc.at:19443/?view=manage&lang=en) on the permitted network. The [public demo](https://shoplab.ppc.at/) accepts no real orders or payments. Use publishable sample data only.

1. At level 2 create a manufacturer, group and supplier under **Master data**. New groups use cent rounding and 20% VAT. Existing groups can round to …9.90 or ….90. A net cost of EUR 10 with 20% markup, 10% minimum markup, cent rounding and no extras yields EUR 14.40 gross.
2. Create or duplicate a product or download the sample CSV. Use UTF-8, semicolons, at most 500 data rows and 1 MB. Map columns and review one row at a time. Reference master records by register number. Preview does not write data. Give each variant a separate SKU such as A-123456 and an MPN and optionally a GTIN. The browser fits a JPEG or PNG into a 400 × 400 JPEG. Keep personal information out of images and text.
3. Enter a reason, save a draft and review its price. Saving withdraws the previous release. With at least one test unit available, level 3 can confirm external availability for missing warehouse rules and approve the saved revision and price with a passkey. Concurrent changes return HTTP 409 for stale revisions. Reload and compare.
4. Reload the shop after about 15 seconds. Search by SKU, switch languages and themes, save a PDF through the print dialog and simulate checkout. Lock and refresh. To unlock, save a draft and approve again. Archival is permanent and preserves history.

Migration 0016 and **ppc-core export-showcase** expose only approved fields of the latest matching revision. **shoplab-probes.service** runs **publish_catalog.py** to atomically replace **www/catalog.json** and reload Seda via HUP. If the service fails the previous version can remain visible. Check service status, logs and public file. For immediate withdrawal during an outage disable the public site until verified. The six static samples remain separate.

Test limits include 1,000 admin items, 100 history entries per product, manual quantities without inventory postings, one image and one variant label per SKU. Bulk imports, variant families, manufacturer PDFs and translated product content remain open.

### Number register and hierarchy

Open **Product editor → Number register**. Search by name, number or legacy key. Migration 0017 registers existing records and future inserts in the same transaction. New internal numbers start at 10001, with l- for suppliers, h- for manufacturers, w- for groups and k- for customer references. The shared sequence can have gaps. Leave the SKU blank to allocate an available A-000001 to A-999999. Existing SKUs remain valid. Customer references must be unique external identifiers. They do not create logins. Document numbering is separate.

Create two suppliers with identical names and compare their numbers. Create two top-level groups and a child with one primary and one additional parent. Select the child as the product's primary group, then optionally add other groups. Use Ctrl or Cmd to select multiple entries. Only the primary product group controls pricing. On release the shop filters by all assigned groups and their ancestors. The primary path is displayed once. Try assigning a descendant as a parent under **Edit hierarchy**. The update must fail. Withdraw active products in the affected subtree before changing parents, then review and release again.

Co-author OpenAI Codex. ShopLab 0.8.32 uniquely identifies SKUs by manufacturer, supplier, manufacturer part number and optional batch. Groups inherit public attributes via the primary path and support rule-based memberships. Administrators may opt into a private-PC cookie with two hours of idle time and a twelve-hour hard limit.

### Sign-in, batches and dynamic groups

- On your own PC select the checkbox under the account ID at the next login. Existing logins are unchanged. The host cookie persists for up to twelve hours from login. The server ends the session after two hours idle or 30 minutes by default. Typing, clicking or scrolling in the visible administration page reports activity at most once every five minutes. Signing out clears the cookie. Product release still requires passkey approval.
- The editor and its CSV sample support the optional **batch** field. MPN and batch are trimmed and case-sensitive. Identical keys without a batch conflict even if archived. Change the supplier or batch and save as another SKU. The same GTIN is allowed for the same manufacturer and MPN. The legacy quick CSV draft without supplier must be completed in the editor before release. Batch inventory movements are pending.
- Under **Edit hierarchy** enter inherited public attributes such as **RAM_GB=16**. Use one key per line. A nearer primary group overrides ancestors, and product values override group values. Secondary paths do not supply defaults. Save the draft again and review the resolved values before release. Keep private information out.
- For a dynamic group, try **RAM_GB**, **At least**, **16** and a maximum gross price of **600.00** euros. The next export includes matching published products. The ceiling is inclusive and numeric comparisons accept nonnegative integers. Availability checks only the test quantity. The storefront combines one attribute at a time with group and text filters.

### AP-14 · Direct customers without migration

On 21 December 2026 Wolfgang Preier chose a fresh start for PPCShop. O-40 does not apply. The register assigns a new customer number without a legacy reference. The old import remains available for other shops.

1. [Open direct customers](https://admin.shoplab.ppc.at:19443/?view=customers&lang=en), choose **New customer** and use fictional data only. Enter at least one named contact with an .invalid email address and one billing address. Additional delivery addresses and contacts are optional.
2. Enter payment terms, early payment period, discounts and gross credit limit in EUR. Product prices are net. Check that late discounts, duplicate email addresses and duplicate VAT IDs are rejected. Give a reason for each change.
3. Level 2 can save drafts. Level 3 can approve invoice purchases for the exact revision with a passkey if the credit limit is positive. Changes return the customer to draft. Test locking and renewed approval. A lock immediately withdraws test approval. Check history and the number register.
4. Test approval creates no account, invitation, order or invoice. Actual billing is pending.

Internal API paths under **/api/v1/customers** use GET for listing and POST with **/save**, **/lock** or **/release**. Migration 0020 retains revisions. Rollback stops when customer data exists.

### Optional import for future shops

Disabled for PPCShop. **PPC_LAB_LEGACY_IMPORT=1** is intended for a separate lab installation of a future shop only. The following steps apply exclusively to that mode.

Co-author OpenAI Codex. [Open customers](https://admin.shoplab.ppc.at:19443/?view=customers&lang=en). Use fictional data only. Customer emails must end in .invalid. Other fields are not anonymised. Imported records persist in the test database and its backups.

1. At level 2 select **Load all four samples** or download each sample or header. Customers are required. Addresses, open items and contracts are optional and must reference customer numbers from the same package. Legacy numbers preserve leading zeros. Existing customer references matching the legacy number appear in preview and are reused on approval. The source does not define its own number range.
2. Use UTF-8 and semicolons. Limit each file to 500 records and the serialized package to 48 KiB. Map each column exactly once if headers differ. The editor suggests mappings from the last 50 imported packages for a matching source. Select the source before choosing files.
3. Select **Preview without saving**. Check number 000001, the block, 14-day term, delivery address, EUR 12.00 balance and contract snapshot. For a second customer compare each currency separately. Review conflicts in the source. Changed records are never merged automatically.
4. At level 3 confirm reconciliation and approve the package with a passkey. The server writes the records in one transaction and compares the stored data to the preview before commit. Replaying a package shows its existing checksum. There are no accounting postings, invitations, mandates or credit approvals.

Internal endpoints **GET /api/v1/customers**, **POST /api/v1/customers/preview** and **POST /api/v1/customers/apply** operate in lab mode. Migration 0019 protects imported packages against accidental rollback. Reassess O-40 for a future shop with legacy data.


### Personal access test

1. Open [Customers](https://admin.shoplab.ppc.at:19443/?view=customers&lang=en). Select an approved fictional customer, enter a reason and confirm **Invite** for one contact with an admin passkey. Hand the code to that person privately. No email. A new code replaces the previous one. The field disappears after two minutes. The code expires after 24 hours.
2. Open [My account](https://shoplab.ppc.at/#account) or [LAN](https://shoplab.ppc.at:18443/#account). Enter the code, create a passkey and confirm sign-in. Check name and customer number after a reload. Sign out and confirm that the code cannot be reused. Sign in again using the passkey.
3. Lock the customer. Reload the shop and verify sign-in fails. Reapproval enables a bound key only for the same customer, name and email. Never reuse contact identities. One key and one concurrent session per contact, maximum two hours. No self-service key reset. The guest basket remains a separate simulation.
4. To reproduce the Edge test set SHOPLAB_PORTAL_TEST=1 with the isolated admin fixture, a separate portal on 19866 and a worker expiring only the first invitation. Check the expired code, successful registration, session cookie, logout, replay rejection, duplicate enrollment and lock. Key recovery and customer lockout alerts are pending before production.

Co-author OpenAI Codex. ShopLab 0.8.32 supports personal invitations after invoice approval. The administrator confirms the contact and revision with a passkey. The contact registers a discoverable passkey at the shop. Editing or locking the customer invalidates sessions and outstanding invitations.

Deploy migration 0021, role ppc_portal with local socket login and a private secrets/portal.env containing PPC_DATABASE_URL. Install betrieb/shoplab-portal.service and insert betrieb/shoplab-portal.toml before the SeDat root route. On rollback disable the route and service first. Keep the database schema.

POST /api/v1/customers/invite · POST /account/{register,login}/{start,finish} · POST /account/me · POST /account/logout · Secure, HttpOnly, SameSite=Strict.

Co-author OpenAI Codex. ShopLab requires SeDat 0.3.3 for outbound PROXY overrides. Accept streamed JSON through the proxy and enforce a 32 KiB limit even without Content-Length. Set SHOPLAB_PORTAL_PROXY=1 to route the test browser through the isolated TLS proxy on loopback port 19867. On the build host, Cargo added the already available aws-lc-rs dependency to the SeDat lockfile offline.


### Test checkout by invoice

1. Publish a product with external test stock in [Product editor](https://admin.shoplab.ppc.at:19443/?view=manage). Approve a fictional customer and invite a contact. Use [My account](https://shoplab.ppc.at/#account). Guest samples disappear after sign-in. A refresh clears the in-memory basket.
2. Check the gross price. The lower of the approved SKU net price and discounted list net wins. No stacking. Items below minimum margin are hidden. The lab uses 20% VAT, gross rounded per unit, free delivery and at most 50 distinct products with up to 99 units each.
3. Choose billing and delivery addresses. The selected billing address can serve as delivery address. Review the invoice terms and confirm a test order. Check the LAB number, addresses, prices and tax in history. Administrators see the customer's entries among the latest 100 shop orders.
4. Verify 3 units in stock, EUR 11.34 net per unit, EUR 27.22 credit. Reject 4 units for stock, 3 for credit. Buy one and retry the same request. The number must remain unchanged. Two concurrent requests for the remaining credit must create only one more order. Test stale prices, wrong addresses and customer lock.
5. The lab subtracts all test orders from the published quantity and customer limit. No automatic replenishment or credit release. Cancellation, actual warehouse reservations, open receivables and journal posting remain pending. Migration 0022 refuses rollback with orders present.

Co-author OpenAI Codex. ShopLab 0.8.32 connects personal pricing, address selection, credit and external test stock to invoice test orders. A confirmation and the latest 50 orders are available per contact. Austrian addresses only, no invoicing, mail, payment or dispatch.

POST /account/account · POST /account/quote · POST /account/place
