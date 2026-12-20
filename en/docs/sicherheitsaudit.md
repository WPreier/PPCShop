> English machine translation for review · Co-author OpenAI Codex · [German source](../../docs/sicherheitsaudit.md)

# Safety audit and safety report (CRA)

Situation as at 0.3.1 (9.12.2026). Basis: Cyber Resilience Act, Regulation (EU) 2024/2847, Annex I (basic requirements) and Articles 14 (report obligations, from 11.9.2026), ShopPlan chapters 29, 32 and 46. The same procedure applies to: `ppc-sealservice`.

## 1 Two levels

| Level | Was | When | Where online |
|---|---|---|---|
| **Safety report** (automatic) | Components, vulnerabilities (RustSec), unmaintained and withdrawn packages, licenses, mystery search, own reviews; traffic light GRÜN/ORANGE/ROT | once weekly (Monday), after each merge in `main`by hand | Branch [`sicherheitsberichte`](https://github.com/WPreier/PPCShop/tree/sicherheitsberichte): `aktuell.md`, history of `berichte/JJJJ/` (Markdown + JSON); additionally as an artifact at the CI run; later on `/offen/` |
| **Security audit** (man + tools) | Examination against CRA Annex I with the list in Section 3, Self-attack (Ch. 32), review of assessments | before each stage (decrease), before each release with security reference, at least annually | `sicherheit/audits/JJJJ-MM-TT.md` in the repository (public), result in CHANGELOG |

## 2 Safety report

* Create: `ci/sicherheitsbericht.sh` (needs `cargo-deny`), earnings in `ziel/sicherheitsbericht/bericht.{md,json}`.
* Workflow: `.github/workflows/sicherheitsbericht.yml` puts every report on the branch `sicherheitsberichte` ab. The branch is only supplemented, never rewritten; the Git history is the proof.
* Reviews: Each message is received in `sicherheit/bewertungen.toml` a status (`betroffen`, `nicht_betroffen`, `behoben`, `in_arbeit`) on the grounds and time limit. This is the basis for VEX (Ch. 46).
* Traffic lights and deadlines:

| Traffic light | Meaning | Deadline |
|---|---|---|
| GRÜN | nothing open | – |
| ORANGE | Unvalued notes (not maintained, withdrawn) or license errors | evaluate within 7 days |
| ROT | open or unvalued vulnerability, secret in repository | immediately; actively exploited → early warning to ENISA/CSIRT within 24 hours, message within 72 hours (CRA Art. 14) |

## 3 Audit checklist (CRA Annex I)

| Nr. | Requirement (Annex I) | Proof in PPCShop |
|---|---|---|
| A-01 | no known exploitable vulnerabilities in delivery (Part I 2 a) | GREEN Security Report at the Release Commit |
| A-02 | Safe basic setting (Part I 2 b) | no default passwords; TLS 1.3, hybrid groups first; relapse only with switch (0.1.1) |
| A-03 | Security updates, as automatic as possible (Part I 2 c) | Release cycle, chap. 36; update recording |
| A-04 | Protection against unauthorised access (Part I 2 d) | Roles in PostgreSQL, admin levels with IT ticket (migration 0003), HMAC registration at the signing service |
| A-05 | Confidentiality (Part I 2 e) | TLS PQC to DB, no secrets in the repository (Mystery) |
| A-06 | Integrity (Part I 2 f) | Journal with Hash chain, Ed25519 + ML-DSA-65, Time stamp, WORM, independent `ppc-verify` |
| A-07 | Data minimisation (Part I 2 g) | Chapter 39 Data classes and deletion |
| A-08 | Availability, resistance to DoS (Part I 2 h, i) | sedat input, rate limit, failure model cap. 40 |
| A-09 | Small attack area (part I 2 j) | only services needed; systemd hardening of units |
| A-10 | Limit the consequences of incidents (Part I 2 k) | separate VMs (signing VMs), purposes per key |
| A-11 | Logging of safety-related operations (Part I 2 l) | Journal, admin actions, signing protocol |
| A-12 | Safely delete and transfer data (Part I 2 m) | Kap. 39 |
| B-01 | Components capture, SBOM (Part II 1) | CycloneDX per Crate (`ci/lieferkette.sh`), embedded SBOM (cargo auditory) |
| B-02 | Resolve weaknesses promptly (Part II 2) | Traffic light stops above |
| B-03 | Regular tests and tests (Part II 3) | CI at each push, safety report weekly, audit per stage |
| B-04 | Release fixed vulnerabilities (Part II 4) | Safety instructions and CSAF on `/offen/` (Kap. 29) |
| B-05 | Rules for coordinated disclosure (Part II 5) | `SECURITY.md`, `security.txt` |
| B-06 | Contact address for notifications (Part II 6) | `SECURITY.md` |
| B-07 | secure distribution of updates (Part II 7) | signed release manifest (open, week 1), checksum |
| B-08 | Updates free of charge and with notice (Part II 8) | Update recording, customer information |

Result per point: fulfilled / partially / open, with proof (commit, test, report). Open points are included in the plan as tasks.

## 4 Template for an audit

```
# Sicherheitsaudit <Produkt> <Version> – <Datum>
Prüfer: <Name>  ·  Commit: <hash>  ·  Sicherheitsbericht: <Link auf berichte/…>
| Nr. | Ergebnis | Beleg | Maßnahme / Frist |
| A-01 | … | … | … |
Selbstangriff (Kap. 32): durchgeführte Szenarien, Funde
Zusammenfassung und Freigabe
```
