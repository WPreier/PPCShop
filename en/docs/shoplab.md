> English machine translation for review · Co-author OpenAI Codex · [German source](../../docs/shoplab.md)

# Shoplab · Test stand from 20.12.2026

Co-author: OpenAI Codex

Debian 13, user shopdeploy, directory ~/shoplab. Existing services BMDHelp and Ollama remain separate. Test data only. HTTPS on the LAN address. Transfer from the workplace through the public IP verified. No productive orders.

| Service | Status | Internal function |
|---|---|---|
| shoplab-sedat | d1f7d41 | TLS 18443, HTTP 18080/18081, host shoplab.ppc.at. Catch-all to Seda only via PROXY v2. |
| shoplab-seda | 06f97c3 | 19080, static test page from www, PROXY v2 mandatory. |
| shoplab-mcon | 66e6e14 | 18687 API, 18688 Administration. Only discard, test UI off, no real delivery. |
| shoplab-db | PostgreSQL 18.7 | Rootless Quadlet without network, private socket under run/pg, SCRAM. |
| shoplab-admin | PPCShop 0.8.7 | 18095, roll ppc_core. No SeDat route and no admin account set up. |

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

Co-author: OpenAI Codex. From operation/shoplab only index.html and lab.js to ~/shoplab/www. Secure previous stand and restart shoplab-seda. Without login data, permanent storage or transfer of orders. The shopping cart lives in the memory of the page. Test prices and tax calculation are only for preview purposes.

Browser sample with installed edge and playwright-core in node search path over `node betrieb/shoplab-test.cjs https://shoplab.ppc.at/`. For this URL, the test uses the public IP directly, with normal TLS verification. Test separately in LAN over port 18443. Both paths at the workstation with 390 and 1366 pixels width tested. No independent test from a foreign network.

## Internal administration · 0.8.17

Own Lister https://admin.shoplab.ppc.at:19443/ without public transmission. SeDat checks the source address for interface and API separately. The list initially contains only the workplace. Check both entries in conf/admin-sedat.toml when changing the address. Own user units shoplab-internal-sedat and shoplab-internal-seda. No test scripts in Webroot. The browser calls /api/v1, SeDat removes /api. The Rust API only listens to loopback. RP-ID admin.shoplab.ppc.at and Origin including port 19443 must match.

[Interactive server console, local or SSH](console.md) · Co-author OpenAI Codex. The browser view for accounts is read-only. Renew both certificates before 20.03.2027. The webhook is delayed.

[AP-11 · Local test receiver and queue](ap11.md)

[AP-12 · M-Con discard test](ap12.md)
