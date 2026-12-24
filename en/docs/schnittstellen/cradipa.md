> English version · [German source](../../../docs/schnittstellen/cradipa.md)

# Contract PPCShop ↔ CRADiPa (SD-04 to SD-09)

Version 2 · 10.12.2026 · PPCShop 0.4.1 · CRADiPa `main` 245668c (workspace 0.9.0)

This is the **valid contract** between PPCShop and CRADiPa (decision O-105, ShopPlan ch. 50). CRADiPa refers to this file in its manual. Every change gets a new version here and an entry in the CHANGELOG of both repositories. Implementation on the shop side: crate `crates/ppc-cradipa`.

Unlike SD-01 to SD-03, there is **no simulator**: CRADiPa is open source and runs locally. `ci/cradipa-test.sh` builds `cradipa-edge` at the fixed commit above and plays through SD-04 to SD-07 (CI job `cradipa`). A new CRADiPa version is entered only after a green run.

## 1 Structure and network

* `cradipa-edge` runs as a separate service (O-104) in the core network zone next to `ppc-core`, bound to `127.0.0.1` or the internal network. **No public path** to CRADiPa; anything public is generated statically by `ppc-sitegen` (SD-07).
* Storage of CRADiPa: its own schema `cradipa` with the role `cradipa_app`, or its own SQLite file with a daily backup (CR-05). No access to schemas of the shop.
* Time limits of the shop: 5 s per request, packing station (SD-05 PPWR) 2 s.
* Repetition: up to 3 times after 200, 400, 800 ms on a connection error, timeout or HTTP 502/503/504, each time with a new time and nonce. **Exception `POST /api/v1/epr/record`: no repetition** until CRADiPa evaluates `Idempotency-Key` (CR-08).
* Failure of CRADiPa: orders continue. Product pages use the last stored passport with its date (cache in `ppc-cradipa`), the packing station falls back to "choose the carton manually, measure the empty space", EPR records are marked to be entered later.

## 2 Authentication HMAC v1 (both directions)

Structure as in SD-01 ([signierdienst.md](signierdienst.md)), only the first line of the signing line is different, so that a signature for one service is never valid for the other.

| Header | Contents |
|---|---|
| `PPC-Client` | Identifier: `ppcshop` (shop → CRADiPa), `cradipa` (CRADiPa → shop) |
| `PPC-Zeit` | Unix seconds, at most ±120 s deviation |
| `PPC-Nonce` | 32 hex characters (lower case), only once per client within the time window |
| `PPC-Signatur` | HMAC-SHA256 (hex) over the signing line |

Signing line (line ending `\n`, no line ending at the end):

```
PPC-CRADIPA-v1
<METHODE>
<PFAD mit Abfrageteil genau wie gesendet>
<Client>
<Zeit>
<Nonce>
<SHA-256 des Körpers, hex; leerer Körper = e3b0c442…b855>
```

That is: method, path with the query part exactly as sent, client, time, nonce, SHA-256 of the body in hex (an empty body has the value shown).

* A separate secret per direction, at least 32 bytes, from the secret store of the operation.
* Rejection always with **401** and a short reason without secrets (`Anmeldung fehlt`, `Anmeldung ungültig`, `Zeit außerhalb des Fensters`, `Nonce ungültig`, `Nonce schon verwendet`).
* Only `GET /health` works without authentication.
* Reference for the verification: `ppc_cradipa::katalog::Pruefer` (the same rules for the middleware in `cradipa-edge`, finding CR-01).

Test vector (secret 32 bytes `0x07`):

| Field | Value |
|---|---|
| Method, path | `GET`, `/api/v1/epr/summary?period=2027-01` |
| Client, time, nonce | `ppcshop`, `1800000000`, `00112233445566778899aabbccddeeff` |
| Body | empty |
| HMAC | `1b687fecc198654d7feb618a045740473cf9adca1cf156143c7fbc4e9f833cf6` |

Writing calls additionally carry `Idempotency-Key` (SD-04: CCE hash; SD-05 EPR: `<Sendung>:<Materialcode>`, shipment and material code).

## 3 SD-04 Product data

**Push** on every approval or change of a product:

1. `POST /api/v1/products`, body = CCE v0.1 (`schemas/cce-v0.1.schema.json` in CRADiPa). Response 201 `{"status":"stored","gtin":…}`.
2. For each destination country `GET /api/v1/products/{gtin}?country=AT&date=JJJJ-MM-TT`. Response `{"envelope":…, "policy_decision":{engine_id, policy_pack_version, overall, findings[]}, "registry_status":…}`. The shop checks that `envelope` equals the envelope sent.

* Traffic light `red` blocks sales to this country, `yellow` creates an admin task (ch. 48), `green` releases.
* Journal `COMPLIANCE_GEPRUEFT`: GTIN, CCE hash, `policy_pack_version`, country, traffic light, rule IDs. Evidence per product (migration 0025) adds product number, revision, time of the check and validity.
* **CCE hash v1** = SHA-256 (hex) over the compact JSON representation of the envelope in schema order, as sent (floating point according to serde_json/ryu). It is in the journal and in the seal log (SD-08).

Mapping shop → CCE (implementation `ppc_cradipa::abbildung`):

| CCE | Shop |
|---|---|
| `id` | `urn:cradipa:cce:ppcshop:{gtin}` |
| `product_identity.gs1_digital_link` | `https://ppcshop.at/01/{gtin14}` |
| `product_identity.granularity` | `model` (serial numbers stay in the shop) |
| `product_identity.shop_role` | Role from `hersteller.modell` |
| Weights, dimensions | whole grams and millimetres in the shop, a number in the envelope |
| `recycled_content_pct` | per mille in the shop → percent with one decimal place |
| `capacity_wh` | mWh in the shop → Wh |
| `weee_applicable` | true if there is at least one country in `weee_registered_countries` |
| `vex_status` without an assessment | `{"standard":"none","last_checked":null,"active_exploited_cves":0,"advisory_feed_uri":null}` |
| `trust_tier` | `tier_1_manufacturer_signed` after the manufacturer details have been checked (admin level 2), otherwise `tier_0_unverified_draft` |
| `attestation_mode` | `none` (CRADiPa issues the evidence) |

**Pull for comparison:** at night CRADiPa fetches `GET /api/v1/compliance/katalog` from the shop, authenticated as `cradipa`. Response `{"envelope_version":"0.1.0","etag":…,"count":n,"products":[CCE…]}` and header `ETag`. `etag` = SHA-256 over the lines `gtin:cce-hash\n`, sorted by GTIN. With `If-None-Match: "<etag>"` the shop answers 304 without a body. On the CRADiPa side: adapter `PpcShopCatalogSource` (request to Antigravity).

## 4 SD-05 Packing station and EPR

* `POST /api/v1/ppwr/assess` `{"carton_id", "carton_inner_mm":{l,w,h}|null, "sales_boxes":[{l,w,h}]}` → `{"carton_id","empty_space_pct","compliant_art24"}`. Deviating from the result only with a reason (admin level 1), journal `VERPACKUNG_BEWERTET`.
* `POST /api/v1/epr/record` `{"booked_date":"JJJJ-MM-TT","destination_country_iso2","material_code","mass_grams"}` → 201. One record per shipment and material.
* `GET /api/v1/epr/summary?period=JJJJ-MM` → `{"period_filter","totals_grams":{Land:{Material:Gramm}}}` (country, material, grams). From this the shop creates the monthly document (PDF/A, ch. 23) and seals it.
* Request to Antigravity: customer type (household/commercial), deduction for returns and `Idempotency-Key` in `EprLedger` (CR-08).

## 5 SD-06 Monitoring and reports

* `GET /api/v1/monitoring/scan` daily and on a new feed entry → `{"feeds_scanned","match_count","matches":[…]}`. Matches become cases (SW-01, H-03).
* `POST /api/v1/monitoring/enisa-draft` `{"gtin","vulnerability_id","detected_at_utc","stage":"early_warning24h|notification72h|final_report14d","actively_exploited","affected_member_states","summary"}` → draft with deadlines. The shop starts the reporting clocks and shows the draft; only Wolfgang sends it (level 3). Journal `MELDUNG_ENTWURF`, `MELDUNG_ABGESCHICKT`.

## 6 SD-07 Public pages (static)

* During generation `ppc-sitegen` fetches `GET /api/v1/public/passport/{gtin}?country=AT&lang=de` and renders mandatory blocks and QR SVG statically. Response fields: `gtin, product_name, mpn, gs1_digital_link, qr_svg, country_iso2, lang, policy_decision, cra, dpp, ppwr, gpsr` (implementation `ppc_cradipa::antworten::Pass`; additional fields are tolerated).
* Nothing is published if the traffic light is red, the manufacturer or the manufacturer's address is missing, or the end of support is missing for CRA products (`Pass::veroeffentlichbar`).
* Also static on the same origin: `/pass/{gtin}.json`, `/01/{gtin14}`.
* `<cradipa-passport>` only as an enhancement, after CR-06 and CR-07.

## 7 SD-08 Seals and SD-09 MCP

* SD-08 way 1 (implemented in 0.4.1, `ppc_cradipa::journal`, migration 0006): every piece of evidence becomes a journal event; if it refers to a document, the file hash is bound in the canonical payload and also referenced in `doc_sha256`. The event hash goes into the Merkle tree of the daily seal → PPC-Seals → repository `ppcshop-seal`. All types are information only (`nur_information`), payload canonical without floating point, `event_id` as UUID v5 from type, reference and content (same evidence = no second event):

| Type | Reference | Contents | `doc_sha256` |
|---|---|---|---|
| `COMPLIANCE_GEPRUEFT` | `ARTIKEL:{gtin}` | gtin, cce_hash, land, ampel (gruen/gelb/rot), regelstand, engine, regeln; per product also artikelnummer, revision, geprueft, gueltig_bis | CCE hash |
| `VERPACKUNG_BEWERTET` | `SENDUNG:{nr}` | sendung, karton, leerraum_promille, art24_eingehalten, abweichung_begruendung | – |
| `EPR_GEBUCHT` | `SENDUNG:{nr}` | sendung, land, material, gramm | – |
| `EPR_MONATSBELEG` | `EPR:{JJJJ-MM}` | periode, beleg_sha256, summe_sha256 | document, total |
| `MELDUNG_ENTWURF` | `MELDUNG:{kennung}` | gtin, kennung, stufe, entwurf_sha256 | draft |
| `MELDUNG_ABGESCHICKT` | `MELDUNG:{kennung}` | gtin, kennung, stufe, gesendet_sha256, eingangsbestaetigung | content sent |
| `NACHWEIS_ERFASST` | `ARTIKEL:{gtin}` | gtin, art (sbom, sd_jwt, zk), sha256 | evidence |

 Way 2: `TransparencySealPort` with `PpcSealServiceProxy` in CRADiPa (`POST https://seals.ppc.at/v1/hashes`). Retention at least 10 years.
* SD-09: the MCP server of the shop passes on `cradipa_validate_gtin`, `cradipa_evaluate_product`, `cradipa_assess_ppwr_carton`, `cradipa_generate_dpp_qr` read-only, with the admin level of the caller. No writing call through MCP.

Both are built with the respective stage (ch. 50 §7); the paths are already fixed here.

## 8 Findings from the contract test

| No. | Finding | Consequence in the shop |
|---|---|---|
| CR-01 | `cradipa-edge` does not check authentication yet | The shop sends the headers anyway; production only after this is fixed |
| CR-02 | fixed development key without `CRADIPA_ISSUER_SEED_HEX` | production only after this is fixed |
| CR-08 (new) | `POST /api/v1/epr/record` does not evaluate `Idempotency-Key`; sent twice = double the weight (checked on 10.12.2026) | The shop never repeats EPR records |
| CR-09 (new) | The response of `/api/v1/ppwr/assess` contains no volumes (only `empty_space_pct`) | The shop stores only the percentage; volumes would be helpful as evidence |

For CR-03 to CR-07 see ShopPlan ch. 50 §5.

## 9 Versions

* Version 1 (10.12.2026, PPCShop 0.4.0): first version according to ch. 50 of plan 1.0.26 and memo 01 from Antigravity; tested against CRADiPa 245668c.
* Version 2 (10.12.2026, PPCShop 0.4.1): SD-08 way 1 with the seven journal event types (§7).

Co-author: OpenAI Codex
