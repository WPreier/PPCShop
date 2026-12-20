> English machine translation for review · Co-author OpenAI Codex · [German source](../../docs/sedat-kern.md)

# sedat core: finding of 9.12.2026

See shopplan chap. 02 and 41 `sedat-kern` as **versioned common Crate from the sedat repository** (TLS with aws-lc-rs, ACME DNS-01, limits, barriers, audit log, Prometheus; with Landlock and seccomp according to chapter 14). The Commission has examined [WPreier/sedat]](https://github.com/WPreier/sedat) on stand `fbd58b3` (Version 0.2.14, 8.12.2026).

## What is there?

sedat is **a** Crate with library (`src/lib.rs`Name `sedat`) and programme. Public modules that PPCShop can use:

| Module | Contents | Benefits for PPCShop |
|---|---|---|
| `sedat::tls` | `ensure_crypto_provider()`, `offers_hybrid_pq_kx()`, server TLS from PEM, `serve_https` | Server TLS for internal services (Admin API, delivery API) from week 5 |
| `sedat::hardening` | `drop_privileges`, `apply_sandbox`, seccomp filter, `sd_notify_ready`/`watchdog` | Hardening of each PPCShop service (Ch. 14 point 1) |
| `sedat::limits` | Rate, lock, split locklist | Limits in ppc-edge |
| `sedat::audit` | Audit sink | Audit log of the services |
| `sedat::acme` | ACME DNS-01 | Certificate for the database (Ch. 05), later |

## Gaps compared to the plan

| Nr. | Vulnerability | Page 3 | Proposal |
|---|---|---|---|
| SK-1 | No own Crate `sedat-kern`. Those who take the library will get the entire proxy (hyper, ACME client, admin, HTTP/3 optional). | greater dependence and SBOM than necessary | in sedat a workspace with `sedat-kern` (tls, hardening, limits, audit) and `sedat` Create (Program) |
| SK-2 | No Git tags or releases. | PPCShop can only set a commit, not a version (Chapter 14 point 6: "Reconcil security corrections in each release) | One day per version `v0.2.14` etc. |
| SK-3 | Edition 2021, minimum version Rust 1.75; PPCShop needs Edition 2024 and Rust 1.88. | no problem for use, only uneven | Adjust on occasion |
| SK-4 | For TLS clients (e.g. B. The database service) offers nothing sedat. | PPCShop has its own code (`ppc_db::verbindung`) | leave or later after `sedat-kern` Move |
| SK-5 | Plan calls sedat **0.2.10** (checked 8.12.2026), the repository is available at **0.2.14**. | State of the art | 0.2.11 to 0.2.14 are rate limit per route, passive health check, license only Apache 2.0, title, manufacturer specifications: no contradiction to the plan; cap. 28 set to 0.2.14 for the next plan version |

## Decision for level 0

PPCShop does not have an HTTP service in Level 0. `sedat-kern` The first service (Admin API, week 5) is therefore only integrated: as a Git dependency on a fixed commit or a Git dependency. Tag, in `deny.toml` The Commission has decided to open the procedure. Until then, nothing is integrated.
