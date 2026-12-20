> English machine translation for review · Co-author OpenAI Codex · [German source](../../../docs/schnittstellen/zeitstempel.md)

# SD-02 Time stamp according to RFC 3161

Contract between `ppc-ledger zeitstempeln` and a time stamp service. Objective: qualified electronic time stamp according to eIDAS (Regulation (EU) No 910/2014, Art. 41/42) of a trust service provider from the EU trust list (V-39). Provisionally accepted by `tsa-sim` (ShopTest 0.2.0). Code: `crates/ppc-zeitstempel`.

## Request

* `POST <PPC_TSA_URL>`, `Content-Type: application/timestamp-query`body `TimeStampReq` (DER) according to RFC 3161, section 2.4.1.
* `messageImprint`The bytes of the tag seal (i.e. the seal hash, which is also used as a `vorgaenger` The next seal is in the next seal).
* `nonce`: 64 bit random; `certReq` = true; none `reqPolicy` (Provider Directive).
* Answer `Content-Type: application/timestamp-reply`, 64 KiB at most.

## PPCShop check (everything must be right)

1. `status` = granted (0) or grantedWithMods (1).
2. Token is CMS `SignedData` with `eContentType` id-ct-TSTInfo (1.2.840.113549.1.9.16.1.4) and exactly one signature.
3. `messageImprint` and `nonce` equal to the request.
4. Signed attributes `contentType` and `messageDigest` available and appropriate; signature about the DER set of signed attributes.
5. Signature Certificate: Extended Key Usage Extension **Critical** and **only** `timeStamping` (1.3.6.1.5.5.7.3.8, RFC 3161, section 2.3), valid for `genTime`issued from a trust anchor `PPC_TSA_ANKER`.
6. Supported: ECDSA P-256/P-384, RSA PKCS#1 v1.5 and RSA-PSS (from 2048 bit) with SHA-256/384/512.

## Storage

* Database: `journal.zeitstempel` (one seal of exactly one, unchangeable; `journal.zeitstempel_ablegen` The number of seals and hash is checked).
* Files: `siegel-NNNNNN.tsr` (DER tokens) next to the seal, on the seal side and in the WORLD.
* Third party verification: `openssl ts -verify -data <signierte Bytes> -in siegel-NNNNNN.tsr -token_in -CAfile <anker.pem>`.

## Errors

No time stamp → the seal remains valid, the barrel reports the error and will catch up with the next run (seal without time stamp are stamped in turn). The WORK tray is waiting for the time stamp (except `PPC_WORM_OHNE_ZEITSTEMPEL=1`).

## Open to the real provider (V-39)

Registration with the provider (user/password or client certificate), price per stamp (around 365 stamps per year), trust anchor from the EU trust list, availability.
