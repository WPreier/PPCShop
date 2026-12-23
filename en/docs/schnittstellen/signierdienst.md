> English version · [German source](../../../docs/schnittstellen/signierdienst.md)

# SD-01 Signing service, protocol v1

Contract between `ppc-ledger` (client) and the signing service on the signing VM (`ppc-signer dienst`). Provisionally accepted by `signier-sim` (ShopTest 0.2.0). Code: `crates/ppc-signer/src/{protokoll,dienst,client}.rs`.

## Transport

* HTTP/1.1 in the admin network; TLS 1.3 is planned (Clevis/Tang unlocks the key at startup, O-32). With TLS, the client names the CA in `PPC_SIGNER_CA`.
* Request body at most 64 KiB, otherwise 413.

## Authentication per request

| Header | Contents |
|---|---|
| `PPC-Client` | Client identifier, e.g. `ppc-ledger` |
| `PPC-Zeit` | Unix seconds; ±120 s from the clock of the service are allowed |
| `PPC-Nonce` | 32 hex characters, lower case; each nonce only once per client within the time window |
| `PPC-Signatur` | HMAC-SHA256 in hex over the line below |

Signed line (line ending `\n`, none at the end):

```
PPC-SIGNER-v1
<METHODE>
<PFAD>
<client>
<zeit>
<nonce>
<sha256(körper) hex>
```

The secret of each client has at least 32 bytes. Each client has a list of permitted purposes (`journal`, later `beleg`). Comparison in constant time.

## Endpoints

| Method, path | Authentication | Response |
|---|---|---|
| `GET /v1/gesund` | no | 200 `{"dienst": …}` |
| `GET /v1/schluessel` | yes | 200: list of the public keys of the permitted purposes in the format `<id>.oeffentlich.json` (`id`, `zweck`, `ed25519`, `ml_dsa_65`, hex) |
| `POST /v1/journal-siegel` | yes, purpose `journal` | 200: seal `{"siegel": <körper>, "ed25519": hex, "ml_dsa_65": hex}` |

The body is the seal body from `ppc-siegel` (fields `art`=`PPC-SIEGEL`, `version`=1, `nr`, `von_seq`, `bis_seq`, `letzter_hash`, `merkle_wurzel`, `anzahl_belege`, `erstellt`, `vorgaenger`, `schluessel`), unknown fields are forbidden. What is signed is `"PPC-SIEGEL" 0x00 0x01` and the body in RFC 8785 form.

## Rules of the service

1. **Continuity:** `nr` = last number + 1, `von_seq` = last `bis_seq` + 1, `vorgaenger` = SHA-256 of the signed bytes of the last seal (64 zeros for the first one). Otherwise 409.
2. **Idempotency:** the same body as for the last seal returns the same seal again (200). After an error while saving in the database, the client can therefore repeat the request without the service counting on.
3. The service writes its state (last seal) durably before it answers.

## Error codes

400 body invalid · 401 authentication missing/invalid/time/nonce · 403 purpose not permitted · 404 unknown · 409 no continuity or wrong key · 413 too large · 500 internal error.

## Duties of the client

* Verifies every seal with the **configured** public key (`PPC_SIGNER_OEFFENTLICH`), not with the one the service reports, and requires the returned body to equal the one sent. Otherwise nothing is stored (faults `falsche_signatur`, `anderer_koerper` in the simulator).
* On 5xx or a timeout (30 s), repeats later with the same body.
