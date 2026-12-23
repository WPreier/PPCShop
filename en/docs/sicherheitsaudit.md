> English version · [German source](../../docs/sicherheitsaudit.md)

# Security audit and security report (CRA)

As of 0.3.1 (9.12.2026). Basis: Cyber Resilience Act, Regulation (EU) 2024/2847, Annex I (essential requirements) and Art. 14 (reporting obligations, from 11.9.2026), ShopPlan ch. 29, 32 and 46. The same procedure applies to `ppc-sealservice`.

## 1 Two levels

| Level | What | When | Where online |
|---|---|---|---|
| **Security report** (automatic) | Components, vulnerabilities (RustSec), unmaintained and withdrawn packages, licences, secret scan, own assessments; traffic light GRÜN/ORANGE/ROT (green/orange/red) | weekly (Mondays), after every merge into `main`, manually | Branch [`sicherheitsberichte`](https://github.com/WPreier/PPCShop/tree/sicherheitsberichte): `aktuell.md`, history under `berichte/JJJJ/` (Markdown + JSON); also as an artifact of the CI run; later on `/offen/` |
| **Security audit** (people + tools) | Check against CRA Annex I with the list in section 3, self-attack (ch. 32), review of the assessments | before every stage (acceptance), before every release relevant to security, at least once a year | `sicherheit/audits/JJJJ-MM-TT.md` in the repository (public), result in the CHANGELOG |

## 2 Security report

* Create: `ci/sicherheitsbericht.sh` (needs `cargo-deny`), result in `ziel/sicherheitsbericht/bericht.{md,json}`.
* Workflow: `.github/workflows/sicherheitsbericht.yml` stores every report on the branch `sicherheitsberichte`. The branch is only added to, never rewritten; the Git history is the evidence.
* Assessments: every advisory gets a status in `sicherheit/bewertungen.toml` (`betroffen`, `nicht_betroffen`, `behoben`, `in_arbeit`: affected, not affected, fixed, in progress) with a reason and a deadline. This is the basis for VEX (ch. 46).
* Traffic light and deadlines:

| Light | Meaning | Deadline |
|---|---|---|
| GRÜN | nothing open | – |
| ORANGE | notes without an assessment (unmaintained, withdrawn) or licence errors | assess within 7 days |
| ROT | open or unassessed vulnerability, secret in the repository | immediately; actively exploited → early warning to ENISA/CSIRT within 24 h, notification within 72 h (CRA Art. 14) |

## 3 Checklist for the audit (CRA Annex I)

| No. | Requirement (Annex I) | Evidence in PPCShop |
|---|---|---|
| A-01 | no known exploitable vulnerabilities on delivery (Part I 2 a) | Security report GRÜN at the release commit |
| A-02 | secure default configuration (Part I 2 b) | no default passwords; TLS 1.3, hybrid groups first; fallback only with a switch (0.1.1) |
| A-03 | security updates, automatic where possible (Part I 2 c) | Release cycle ch. 36; update record |
| A-04 | protection against unauthorised access (Part I 2 d) | Roles in PostgreSQL, admin levels with IT ticket (migration 0003), HMAC authentication at the signing service |
| A-05 | confidentiality (Part I 2 e) | TLS PQC to the database, no secrets in the repository (secret scan) |
| A-06 | integrity (Part I 2 f) | Journal with hash chain, daily seal Ed25519 + ML-DSA-65, timestamp, WORM, independent `ppc-verify` |
| A-07 | data minimisation (Part I 2 g) | Ch. 39 data classes and deletion |
| A-08 | availability, resilience against DoS (Part I 2 h, i) | sedat entry point, rate limiting, failure model ch. 40 |
| A-09 | small attack surface (Part I 2 j) | only the services needed; systemd hardening of the units |
| A-10 | limit the impact of incidents (Part I 2 k) | separate VMs (signing VM), purposes per key |
| A-11 | logging of security-relevant events (Part I 2 l) | Journal, admin actions, signing log |
| A-12 | delete and transfer data securely (Part I 2 m) | Ch. 39 |
| B-01 | record components, SBOM (Part II 1) | CycloneDX per crate (`ci/lieferkette.sh`), embedded SBOM (cargo auditable) |
| B-02 | fix vulnerabilities promptly (Part II 2) | traffic light deadlines above |
| B-03 | regular tests and reviews (Part II 3) | CI on every push, weekly security report, audit per stage |
| B-04 | publish fixed vulnerabilities (Part II 4) | Security notices and CSAF on `/offen/` (ch. 29) |
| B-05 | policy on coordinated disclosure (Part II 5) | `SECURITY.md`, `security.txt` |
| B-06 | contact address for reports (Part II 6) | `SECURITY.md` |
| B-07 | secure distribution of updates (Part II 7) | signed release manifest (open, week 1), checksums |
| B-08 | updates free of charge and with a notice (Part II 8) | update record, customer information |

Result per item: met / partly / open, with evidence (commit, test, report). Open items go into the plan as tasks.

## 4 Template for an audit

```
# Security audit <product> <version> – <date>
Auditor: <name>  ·  Commit: <hash>  ·  Security report: <link to berichte/…>
| No. | Result | Evidence | Measure / deadline |
| A-01 | … | … | … |
Self-attack (ch. 32): scenarios carried out, findings
Summary and approval
```
