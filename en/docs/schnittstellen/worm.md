> English machine translation for review · Co-author OpenAI Codex · [German source](../../../docs/schnittstellen/worm.md)

# SD-03 WORK File via S3 Object Lock

Contract between `ppc-ledger worm-ablegen` and an S3-compatible object memory with Object Lock. Provisionally accepted by `worm-sim` (ShopTest 0.2.0). Code: `crates/ppc-worm`.

## Requirements for storage

* Bucket with **Versioning** and **Object Lock** (on the installation).
* Access only for PPCShop: Rights `s3:PutObject`, `s3:GetObject`, `s3:GetObjectRetention`, `s3:ListBucket`; **none** `s3:DeleteObject`, **none** `s3:BypassGovernanceRetention`.
* Login AWS Signature Version 4 (Head `Authorization`, `x-amz-date`, `x-amz-content-sha256`), Path style `https://<endpunkt>/<bucket>/<schlüssel>`.

## Deposit per seal

| Object | Contents |
|---|---|
| `siegel/siegel-NNNNNN.json` | the seal |
| `siegel/siegel-NNNNNN.tsr` | the time stamp (if available) |

Per object: `PUT` with `x-amz-object-lock-mode: COMPLIANCE`, `x-amz-object-lock-retain-until-date` ==References== January **8. Year** after the seal year (7 full following years, § 132 BAO), `x-amz-checksum-sha256` and `x-amz-meta-ppc-sha256`.

## Rules

1. Before `HEAD`: if there is an object with the same SHA-256, it is considered to be discarded (repetition without doubles). Other content → Error, nothing is overwritten.
2. After the `PUT` again `HEAD`: mode COMPLIANCE and blocking period at least as required, otherwise errors (disorder `sperre_vergessen`).
3. The journal is published in the form of a `art = worm`, `ziel = worm:<bucket>/<schlüssel>@<version>`.

## Errors

503/SlowDown or timeout → next run. Missing lock → Alarm, seal is not considered in the WORLD.

## D4 · Decision of 17.12.2026 (O-09, V-08)

Co-author: OpenAI Codex

The previous adapter describes a single target. Save first locally in MinIO. Create a permanent copy order to an EU provider with Object Lock COMPLIANCE for at least seven years. Use the later deadline from seven years from storage, above calendar rule and longer professional periods. Keep both versions and test values separately. Same hash alone is not enough when repeating. Only after having read back and confirmed hash, mode and deadline of the external version is the archive complete. Alert residue and make up. Providers, second link, extinguishing test and restoration from the EU copy are open.
