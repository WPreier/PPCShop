> English machine translation for review · Co-author OpenAI Codex · [German source](../../docs/shoplab.md)

# Shoplab · Test stand from 21.12.2026

Co-author: OpenAI Codex

Debian 13, user shopdeploy, directory ~/shoplab. Existing services BMDHelp and Ollama remain separate. Test data only. HTTPS on the LAN address. Transfer from the workplace through the public IP verified. No productive orders.

| Service | Status | Internal function |
|---|---|---|
| shoplab-sedat | 3755b5f | TLS 18443 · /account → 18096 (PROXY off) · / → 19080 (PROXY v2) |
| shoplab-portal | 0.8.30 | 127.0.0.1:18096 · ppc_portal |
| shoplab-seda | 06f97c3 | 19080, static test page from www, PROXY v2 mandatory. |
| shoplab-mcon | 66e6e14 | 18687 API, 18688 Administration. Only discard, test UI off, no real delivery. |
| shoplab-db | PostgreSQL 18.7 | Rootless Quadlet without network, private socket under run/pg, SCRAM. |
| shoplab-admin | 0.8.30 | 127.0.0.1:18095 · ppc_core · admin.shoplab.ppc.at:19443 |

SeDat binds TLS to 192.168.191.130:18443. The remaining shoplab TCP services remain on loopback. This does not protect against other local processes. The four user units run under the same UID, PostgreSQL in the container. Separate from real data users and secrets. No public operation of the debug builds. At SeDat Cargo added the aws-lc-rs dependency in Cargo.lock to the server build. Original under sources/lock.orig. Repeat the lockfile match in the source project before sharing.

## Review as shopdeploy

```sh
cd ~/shoplab
systemctl --user is-active shoplab-{db,admin,mcon,seda,sedat}
ss -ltn
curl --noproxy '*' --resolve shoplab.ppc.at:18443:192.168.191.130 https://shoplab.ppc.at:18443/
curl -fsS http://127.0.0.1:18095/v1/gesund
python3 bin/mailtest.py
```

The mail sample from opt/shoplab-mcon.py creates a test message and checks signature version, acceptance, repetition and conflict. The secret lies in secrets/mcon.yaml. No keys in Git or Drive. On 18.12. 16 journal tests were successful, the ten migrations were repeatable. HTTPS 200, different host 421, direct backend request and both API paths via SeDat 403. The restart of the four application services has been checked. No full host restart. The local configuration archive under backup does not contain keys or data.

The local dump backup/shoplab-20261218.dump was played back into the separate database shoplab_restore_20261218. All ten migration entries were available. Both databases are located in the same cluster. The backup does not yet protect against a failure of the host.

## TLS and external forwarding

SeDat loads fullchain.pem and privkey.pem from ~/shoplab/secrets/tls/le-20261220/ with mode 0600. No keys in Git or Drive. The webhook is delayed. Before 20.03.2027 manually renew. The daily shoplab-tls-check.timer checks the test page and at least 30 days remaining time. Errors are in the user journal, no external alarm. No intentionally wrong host requests in the timer, as SeDat blocks the check address.

Router destination for public TCP 443 is 192.168.191,130 port 18443. Source addresses received. Use the high port for internal split DNA until local redirection is done. No forwarding to Seda, M-Con or Admin. Static simulation with six sample articles. Visitor service, AP-11/12 shipping, real seals, replication and external recovery remain open.

## Shoplab test catalog

Co-author: OpenAI Codex. From operation/shoplab only index.html, sprachen.js, lab.js and portal.js to ~/shoplab/www. Secure previous stand and restart shoplab-seda. Without login data, permanent storage or transfer of orders. The shopping cart lives in the memory of the page. Test prices and tax calculation are only for preview purposes.

Browser sample with installed edge and playwright-core in node search path over `node betrieb/shoplab-test.cjs https://shoplab.ppc.at/`. For this URL, the test uses the public IP directly, with normal TLS verification. Test separately in LAN over port 18443. Both paths at the workstation with 390 and 1366 pixels width tested. No independent test from a foreign network.

## Internal administration · 0.8.30

Own Lister https://admin.shoplab.ppc.at:19443/ without public transmission. SeDat checks the source address for interface and API separately. The list initially contains only the workplace. Check both entries in conf/admin-sedat.toml when changing the address. Own user units shoplab-internal-sedat and shoplab-internal-seda. No test scripts in Webroot. The browser calls /api/v1, SeDat removes /api. The Rust API only listens to loopback. RP-ID admin.shoplab.ppc.at and Origin including port 19443 must match.

[Interactive server console, local or SSH](console.md) · Co-author OpenAI Codex. The browser view for accounts is read-only. Renew both certificates before 20.03.2027. The webhook is delayed.

[AP-11 · Local test receiver and queue](ap11.md)

[AP-12 · M-Con discard test](ap12.md)

## Product editing and publication · 0.8.30

Co-author OpenAI Codex. PPCShop 0.8.30 introduces a central register of supplier, manufacturer, group, product and customer reference numbers. One primary group determines pricing. Additional memberships and multiple parents enable alternate navigation without duplicating products. Direct customers receive their own numbers.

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

Co-author OpenAI Codex. ShopLab 0.8.30 uniquely identifies SKUs by manufacturer, supplier, manufacturer part number and optional batch. Groups inherit public attributes via the primary path and support rule-based memberships. Administrators may opt into a private-PC cookie with two hours of idle time and a twelve-hour hard limit.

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

Co-author OpenAI Codex. ShopLab 0.8.30 supports personal invitations after invoice approval. The administrator confirms the contact and revision with a passkey. The contact registers a discoverable passkey at the shop. Editing or locking the customer invalidates sessions and outstanding invitations.

Deploy migration 0021, role ppc_portal with local socket login and a private secrets/portal.env containing PPC_DATABASE_URL. Install betrieb/shoplab-portal.service and insert betrieb/shoplab-portal.toml before the SeDat root route. On rollback disable the route and service first. Keep the database schema.

POST /api/v1/customers/invite · POST /account/{register,login}/{start,finish} · POST /account/me · POST /account/logout · Secure, HttpOnly, SameSite=Strict.

Co-author OpenAI Codex. ShopLab requires SeDat 0.3.3 for outbound PROXY overrides. Accept streamed JSON through the proxy and enforce a 32 KiB limit even without Content-Length. Set SHOPLAB_PORTAL_PROXY=1 to route the test browser through the isolated TLS proxy on loopback port 19867. On the build host, Cargo added the already available aws-lc-rs dependency to the SeDat lockfile offline.


### Test checkout by invoice

1. Publish a product with external test stock in [Product editor](https://admin.shoplab.ppc.at:19443/?view=manage). Approve a fictional customer and invite a contact. Use [My account](https://shoplab.ppc.at/#account). Guest samples disappear after sign-in. A refresh clears the in-memory basket.
2. Check the gross price. The lower of the approved SKU net price and discounted list net wins. No stacking. Items below minimum margin are hidden. The lab uses 20% VAT, gross rounded per unit, free delivery and at most 50 distinct products with up to 99 units each.
3. Choose billing and delivery addresses. The selected billing address can serve as delivery address. Review the invoice terms and confirm a test order. Check the LAB number, addresses, prices and tax in history. Administrators see the customer's entries among the latest 100 shop orders.
4. Verify 3 units in stock, EUR 11.34 net per unit, EUR 27.22 credit. Reject 4 units for stock, 3 for credit. Buy one and retry the same request. The number must remain unchanged. Two concurrent requests for the remaining credit must create only one more order. Test stale prices, wrong addresses and customer lock.
5. The lab subtracts all test orders from the published quantity and customer limit. No automatic replenishment or credit release. Cancellation, actual warehouse reservations, open receivables and journal posting remain pending. Migration 0022 refuses rollback with orders present.

Co-author OpenAI Codex. ShopLab 0.8.30 connects personal pricing, address selection, credit and external test stock to invoice test orders. A confirmation and the latest 50 orders are available per contact. Austrian addresses only, no invoicing, mail, payment or dispatch.

POST /account/account · POST /account/quote · POST /account/place
