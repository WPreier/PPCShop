> English version · [German source](../../../docs/schnittstellen/zeitstempel.md)

# SD-02 Timestamp according to RFC 3161

Contract between `ppc-ledger zeitstempeln` and a timestamp service. Goal: a qualified electronic timestamp according to eIDAS (Regulation (EU) No 910/2014, Art. 41/42) from a trust service provider on the EU trusted list (V-39). Provisionally accepted by `tsa-sim` (ShopTest 0.2.0). Code: `crates/ppc-zeitstempel`.

## Request

* `POST <PPC_TSA_URL>`, `Content-Type: application/timestamp-query`, body `TimeStampReq` (DER) according to RFC 3161 section 2.4.1.
* `messageImprint`: SHA-256 over the signed bytes of the daily seal (that is, the seal hash that also appears as `vorgaenger` in the next seal).
* `nonce`: 64 random bits; `certReq` = true; no `reqPolicy` (provider policy).
* Response `Content-Type: application/timestamp-reply`, at most 64 KiB.

## Verification by PPCShop (everything must be correct)

1. `status` = granted (0) or grantedWithMods (1).
2. The token is CMS `SignedData` with `eContentType` id-ct-TSTInfo (1.2.840.113549.1.9.16.1.4) and exactly one signature.
3. `messageImprint` and `nonce` equal the request.
4. The signed attributes `contentType` and `messageDigest` are present and match; the signature covers the DER set of the signed attributes.
5. Signing certificate: extension Extended Key Usage **critical** and **only** `timeStamping` (1.3.6.1.5.5.7.3.8, RFC 3161 section 2.3), valid at `genTime`, issued by a trust anchor from `PPC_TSA_ANKER`.
6. Supported: ECDSA P-256/P-384, RSA PKCS#1 v1.5 and RSA-PSS (from 2048 bits) with SHA-256/384/512.

## Storage

* Database: `journal.zeitstempel` (exactly one per seal, immutable; `journal.zeitstempel_ablegen` checks the seal number and hash).
* Files: `seal-NNNNNN.tsr` (DER token) next to the seal, on the seal page and in WORM storage.
* Verification by third parties: `openssl ts -verify -data <signierte Bytes> -in seal-NNNNNN.tsr -token_in -CAfile <anker.pem>`.

## Error cases

No timestamp → the seal stays valid, the run reports the error and catches up in the next run (seals without a timestamp are stamped in order). WORM storage waits for the timestamp (unless `PPC_WORM_OHNE_ZEITSTEMPEL=1`).

## Open for the real provider (V-39)

Authentication with the provider (user/password or client certificate), price per stamp (about 365 stamps per year), trust anchor from the EU trusted list, availability.
