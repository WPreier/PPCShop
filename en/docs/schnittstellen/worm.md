> English version · [German source](../../../docs/schnittstellen/worm.md)

# SD-03 WORM storage through S3 Object Lock

Contract between `ppc-ledger worm-ablegen` and an S3-compatible object store with Object Lock. Provisionally accepted by `worm-sim` (ShopTest 0.2.0). Code: `crates/ppc-worm`.

## Requirements for the storage

* Bucket with **versioning** and **Object Lock** (switched on when the bucket is created).
* Access for PPCShop only: permissions `s3:PutObject`, `s3:GetObject`, `s3:GetObjectRetention`, `s3:ListBucket`; **no** `s3:DeleteObject`, **no** `s3:BypassGovernanceRetention`.
* Authentication with AWS Signature Version 4 (headers `Authorization`, `x-amz-date`, `x-amz-content-sha256`), path style `https://<endpunkt>/<bucket>/<schlüssel>`.

## Objects per seal

| Object | Contents |
|---|---|
| `seal/seal-NNNNNN.json` | the seal |
| `seal/seal-NNNNNN.tsr` | the timestamp (if there is one) |

Per object: `PUT` with `x-amz-object-lock-mode: COMPLIANCE`, `x-amz-object-lock-retain-until-date` = start of 1 January in the **8th year** after the year of the seal (7 full following years, § 132 BAO), `x-amz-checksum-sha256` and `x-amz-meta-ppc-sha256`.

## Rules

1. `HEAD` first: if the object exists with the same SHA-256, it counts as stored (repetition without duplicates). Different content → error, nothing is overwritten.
2. `HEAD` again after the `PUT`: mode COMPLIANCE and a retention period at least as long as requested, otherwise an error (fault `sperre_vergessen`).
3. It is recorded in the journal as a publication with `art = worm`, `ziel = worm:<bucket>/<schlüssel>@<version>`.

## Error cases

503/SlowDown or timeout → next run. Missing lock → alarm, the seal counts as not stored in WORM.

## D4 · Decision of 17.12.2026 (O-09, V-08)

Co-author: OpenAI Codex

The adapter so far describes a single target. In future, store locally in MinIO first. Create a durable copy job to an EU provider with Object Lock COMPLIANCE for at least seven years. Use the latest end date out of seven years from storage, the calendar rule above and longer statutory periods. Record both versions and checksums separately. On repetition, the same hash alone is not sufficient. The archive is complete only after reading back and confirming hash, mode and retention period of the external version. Raise an alarm for a backlog and catch up. The provider, the second connection, a deletion test and recovery from the EU copy are open.
