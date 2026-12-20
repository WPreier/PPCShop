> English machine translation for review · Co-author OpenAI Codex · [German source](../../../docs/schnittstellen/signierdienst.md)

# SD-01 Signing Service, log v1

Contract between `ppc-ledger` (client) and the signing service on the signing VM (`ppc-signer dienst`). Provisionally accepted by `signier-sim` (ShopTest 0.2.0). Code: `crates/ppc-signer/src/{protokoll,dienst,client}.rs`.

## Transport

* HTTP/1.1 in the admin network; TLS 1.3 provided (Clevis/Tang unlocks the key at startup, O-32). With TLS, the client gives CA in `PPC_SIGNER_CA` an.
* Request body maximum 64 KiB, otherwise 413.

## Registration per request

| Head | Contents |
|---|---|
| `PPC-Client` | The client identifier is a number that is not a client identifier. B. `ppc-ledger` |
| `PPC-Zeit` | Unix seconds; ±120 s are allowed to the service clock |
| `PPC-Nonce` | 32 characters hexa, lowercase; each None per client only once in the window |
| `PPC-Signatur` | HMAC-SHA256 hex over the line below |

Signed line (line end) `\n`), no final one):

```
PPC-SIGNER-v1
<METHODE>
<PFAD>
<client>
<zeit>
<nonce>
<sha256(körper) hex>
```

The secret per client has at least 32 bytes. Each client has a list of permitted purposes (`journal`, later `beleg`). Comparison in constant time.

## Endpoints

| Method, Path | Notification | Answer |
|---|---|---|
| `GET /v1/gesund` | No | 200 `{"dienst": …}` |
| `GET /v1/schluessel` | ja | 200: List of public keys of allowed purposes in format `<id>.oeffentlich.json` (`id`, `zweck`, `ed25519`, `ml_dsa_65`(hex) |
| `POST /v1/journal-siegel` | Yes, purpose `journal` | 200: Seal `{"siegel": <körper>, "ed25519": hex, "ml_dsa_65": hex}` |

The body is the seal body from `ppc-siegel` (Fields) `art`=`PPC-SIEGEL`, `version`=1, `nr`, `von_seq`, `bis_seq`, `letzter_hash`, `merkle_wurzel`, `anzahl_belege`, `erstellt`, `vorgaenger`, `schluessel`), unknown fields are forbidden. Signed `"PPC-SIEGEL" 0x00 0x01` and the body in RFC-8785 form.

## Rules of service

1. **Connection:** `nr` = last number + 1, `von_seq` = last `bis_seq` + 1, `vorgaenger` = SHA-256 of the signed bytes of the last seal (at the first 64 zeros). Or 409.
2. **Idempotence:** The same body as the last seal provides the same seal once more (200). This allows the client to repeat after an error while saving in the database without the service counting.
3. The service permanently writes its condition (last seal) before the answer.

## Error codes

400 body invalid · 401 Registration missing/invalid/time/nonce · 403 Purpose not allowed · 404 unknown · 409 no connection or wrong key · 413 too large · 500 internal error.

## Client obligations

* Checks each seal with the **configured** Public key (`PPC_SIGNER_OEFFENTLICH`), not with the one reported by the service, and requires that the body returned is equal to the one sent. Otherwise nothing is saved (disorders `falsche_signatur`, `anderer_koerper` The system is designed to be used in the simulator.
* If 5xx or time exceedance (30 s) later again with the same body.
