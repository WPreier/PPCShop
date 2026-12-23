> English version · [German source](../../docs/sedat-kern.md)

# sedat-kern: findings of 9.12.2026

ShopPlan ch. 02 and 41 provide for `sedat-kern` as a **versioned shared crate from the sedat repository** (TLS with aws-lc-rs, ACME DNS-01, limits, blocks, audit log, Prometheus; also Landlock and seccomp according to ch. 14). [WPreier/sedat](https://github.com/WPreier/sedat) was examined at `fbd58b3` (version 0.2.14, 8.12.2026).

## What exists

sedat is **one** crate with a library (`src/lib.rs`, name `sedat`) and a program. Public modules that PPCShop can use:

| Module | Contents | Use for PPCShop |
|---|---|---|
| `sedat::tls` | `ensure_crypto_provider()`, `offers_hybrid_pq_kx()`, server TLS from PEM, `serve_https` | Server TLS for internal services (admin API, delivery API) from week 5 |
| `sedat::hardening` | `drop_privileges`, `apply_sandbox`, seccomp filter, `sd_notify_ready`/`watchdog` | Hardening of every PPCShop service (ch. 14 item 1) |
| `sedat::limits` | Rates, blocks, shared block list | Limits in ppc-edge |
| `sedat::audit` | Audit sink | Audit log of the services |
| `sedat::acme` | ACME DNS-01 | Certificate for the database (ch. 05), later |

## Gaps compared with the plan

| No. | Gap | Consequence | Proposal |
|---|---|---|---|
| SK-1 | No separate crate `sedat-kern`. Anyone using the library gets the whole proxy with it (hyper, ACME client, admin, HTTP/3 optional). | more dependencies and a larger SBOM than necessary | create a workspace in sedat with `sedat-kern` (tls, hardening, limits, audit) and `sedat` (program) |
| SK-2 | No Git tags or releases. | PPCShop can pin only a commit, not a version (ch. 14 item 6: "compare security fixes in every release") | one tag per version, `v0.2.14` and so on |
| SK-3 | Edition 2021, minimum version Rust 1.75; PPCShop needs edition 2024 and Rust 1.88. | no problem for use, only inconsistent | align when convenient |
| SK-4 | sedat offers nothing for TLS clients (e.g. service to database). | PPCShop has its own code for this (`ppc_db::verbindung`) | leave as is or move to `sedat-kern` later |
| SK-5 | The plan names sedat **0.2.10** (checked 8.12.2026), the repository is at **0.2.14**. | outdated in the plan | 0.2.11 to 0.2.14 are a rate limit per route, passive health check, licence Apache-2.0 only, title, manufacturer details: no conflict with the plan; set ch. 28 to 0.2.14 in the next version of the plan |

## Decision for stage 0

PPCShop has no HTTP service in stage 0 yet. `sedat-kern` will therefore be included only with the first service (admin API, week 5): as a Git dependency on a fixed commit or tag, permitted in `deny.toml`. Until then nothing is included.
