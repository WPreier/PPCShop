> English machine translation for review · Co-author OpenAI Codex · [German source](../../../docs/schnittstellen/cradipa.md)

# Contract PPCShop

Version 2 · 10.12.2026 · PPCShop 0.4.1 · CRADiPa `main` 245668c (Workspace 0.9.0)

This is the **valid contract** between PPCShop and CRADiPa (Decision O-105, ShopPlan, chap. 50). CRADiPa refers to this file in its manual. Each change will be updated here and will be added to the CHANGELOG of both repositories. Implementation on shop page: Crate `crates/ppc-cradipa`.

Unlike SD-01 to SD-03, there are **no simulator**: CRADiPa is open and locally runable. `ci/cradipa-test.sh` Builds `cradipa-edge` on the fixed commit top and plays SD-04 through to SD-07 (CI job) `cradipa`). A new CRADiPa stand will be entered after green run.

## 1 Structure and network

* `cradipa-edge` runs as own service (O-104) in the net zone core next `ppc-core`, bound by `127.0.0.1` or the internal network. **No public way** to CRADiPa; Public generated `ppc-sitegen` static (SD-07).
* Memory of CRADiPa: own scheme `cradipa` with roll `cradipa_app` or own SQLite file with daily backup (CR-05). No access to the shop's schemas.
* Shops time limits: 5 s per request, Packing space (SD-05 PPWR) 2 s.
* Replay: up to 3 times after 200, 400, 800 ms for connection errors, time out or HTTP 502/503/504, each time with new time and nonce. **Exception `POST /api/v1/epr/record`: no repetition**, until CRADiPa `Idempotency-Key` evaluated (CR-08).
* CradiPa failure: Orders continue. Product pages use the last saved pass with date (cache in `ppc-cradipa`), the pack space falls on "Select carton manually, measure blank space" back, EPR bookings are marked for rebooking.

## 2 Application HMAC v1 (both directions)

Structure like SD-01 ([signing service.md](signierdienst.md)), only the first line of the signing line is another, so that one signature for one service never applies to the other.

| Head | Contents |
|---|---|
| `PPC-Client` | Identification number: `ppcshop` (shop → CRADiPa), `cradipa` (CRADiPa → Shop) |
| `PPC-Zeit` | Unix seconds, not more than ±120 s deviation |
| `PPC-Nonce` | 32 Hex characters (small letters), per client only once within the time window |
| `PPC-Signatur` | HMAC-SHA256 (hex) via the signing line |

Signing Line (Line End) `\n`, no end of line at the end):

```
PPC-CRADIPA-v1
<METHODE>
<PFAD mit Abfrageteil genau wie gesendet>
<Client>
<Zeit>
<Nonce>
<SHA-256 des Körpers, hex; leerer Körper = e3b0c442…b855>
```

* Each direction a secret of its own, at least 32 bytes, from the secret storage of the operation.
* Rejection always with **401** and short reason without secrets (`Anmeldung fehlt`, `Anmeldung ungültig`, `Zeit außerhalb des Fensters`, `Nonce ungültig`, `Nonce schon verwendet`).
* Without registration only `GET /health`.
* Test reference: `ppc_cradipa::katalog::Pruefer` (the same rules for middleware in `cradipa-edge`The following is a list of the most common findings:

Test vector (secret 32 bytes) `0x07`):

| Field | Value |
|---|---|
| Method, Path | `GET`, `/api/v1/epr/summary?period=2027-01` |
| Client, Time, None | `ppcshop`, `1800000000`, `00112233445566778899aabbccddeeff` |
| Body | empty |
| HMAC | `1b687fecc198654d7feb618a045740473cf9adca1cf156143c7fbc4e9f833cf6` |

Writing calls carry additional `Idempotency-Key` (SD-04: CCE-Hash; SD-05 EPR: `<Sendung>:<Materialcode>`).

## 3 SD-04 Product data

**Push** in the case of each release or amendment of an article:

1. `POST /api/v1/products`, body = CCE v0.1 (`schemas/cce-v0.1.schema.json` in CRADiPa). Answer 201 `{"status":"stored","gtin":…}`.
2. Per country of destination `GET /api/v1/products/{gtin}?country=AT&date=JJJJ-MM-TT`. Answer `{"envelope":…, "policy_decision":{engine_id, policy_pack_version, overall, findings[]}, "registry_status":…}`. The shop checks that: `envelope` the same as the envelope sent.

* Traffic light `red` lock the sale into this country, `yellow` creates an admin task (Ch. 48), `green` Released.
* Journal `COMPLIANCE_GEPRUEFT`: GTIN, CCE-Hash, `policy_pack_version`, country, traffic light, rule IDs.
* **CCE hash v1** = SHA-256 (hex) via the compact JSON representation of the envelope in schema order, as sent (gliding point to serde_json/ryu). He is in the journal and in the seal log (SD-08).

Illustration Shop → CCE (Implementation `ppc_cradipa::abbildung`):

| CCE | Shop |
|---|---|
| `id` | `urn:cradipa:cce:ppcshop:{gtin}` |
| `product_identity.gs1_digital_link` | `https://ppcshop.online/01/{gtin14}` |
| `product_identity.granularity` | `model` (serial numbers remain in the shop) |
| `product_identity.shop_role` | Roll Off `hersteller.modell` |
| Masses, dimensions | full gram and millimeter in the shop, in envelope as number |
| `recycled_content_pct` | Promille in the shop → percent with a decimal place |
| `capacity_wh` | mWh in the shop → Wh |
| `weee_applicable` | if at least one country in `weee_registered_countries` |
| `vex_status` Not evaluated | `{"standard":"none","last_checked":null,"active_exploited_cves":0,"advisory_feed_uri":null}` |
| `trust_tier` | `tier_1_manufacturer_signed` after manufacturer's specification (admin level 2) test, otherwise `tier_0_unverified_draft` |
| `attestation_mode` | `none` (CRAdiPa shows in detail) |

**Pull to synchronize:** CRADiPa picks up at night `GET /api/v1/compliance/katalog` registered as `cradipa`. Answer `{"envelope_version":"0.1.0","etag":…,"count":n,"products":[CCE…]}` and head `ETag`. `etag` = SHA-256 over the lines `gtin:cce-hash\n`, sorted by GTIN. Mit `If-None-Match: "<etag>"` the shop 304 answers without body. On CRADiPa page: Adapter `PpcShopCatalogSource` (Please to Antigravity).

## 4 SD-05 Packing space and EPR

* `POST /api/v1/ppwr/assess` `{"carton_id", "carton_inner_mm":{l,w,h}|null, "sales_boxes":[{l,w,h}]}` → `{"carton_id","empty_space_pct","compliant_art24"}`. Deviation from the result only on grounds (admin level 1), Journal `VERPACKUNG_BEWERTET`.
* `POST /api/v1/epr/record` `{"booked_date":"JJJJ-MM-TT","destination_country_iso2","material_code","mass_grams"}` → 201. A booking per shipment and material.
* `GET /api/v1/epr/summary?period=JJJJ-MM` → `{"period_filter","totals_grams":{Land:{Material:Gramm}}}`. The shop makes the monthly receipt (PDF/A, chap. 23) and seals it.
* Please give us an antigravity: type of customer (household/commercial), withdrawal deduction and `Idempotency-Key` in `EprLedger` (CR-08).

## 5 SD-06 Monitoring and reporting

* `GET /api/v1/monitoring/scan` daily and with new feed entry → `{"feeds_scanned","match_count","matches":[…]}`. The results will be processed (SW-01, H-03).
* `POST /api/v1/monitoring/enisa-draft` `{"gtin","vulnerability_id","detected_at_utc","stage":"early_warning24h|notification72h|final_report14d","actively_exploited","affected_member_states","summary"}` → Draft with deadlines. The shop sets the registration clocks, shows the design; is sent only by Wolfgang (level 3). Journal `MELDUNG_ENTWURF`, `MELDUNG_ABGESCHICKT`.

## 6 SD-07 Public pages (static)

* `ppc-sitegen` fetches while creating `GET /api/v1/public/passport/{gtin}?country=AT&lang=de` and renders mandatory blocks and QR-SVG static. Answer fields: `gtin, product_name, mpn, gs1_digital_link, qr_svg, country_iso2, lang, policy_decision, cra, dpp, ppwr, gpsr` (Implementation of the `ppc_cradipa::antworten::Pass`; additional fields are tolerated).
* Not published at traffic light red, missing manufacturer, missing manufacturer address or missing support end for CRA products (`Pass::veroeffentlichbar`).
* In addition static on the same origin: `/pass/{gtin}.json`, `/01/{gtin14}`.
* `<cradipa-passport>` only as an improvement, according to CR-06 and CR-07.

## 7 SD-08 Seal and SD-09 MCP

* SD-08 path 1 (translated to 0.4.1, `ppc_cradipa::journal`, Migration 0006): each proof becomes a journal event, the file has been bound in document reference in the canonical useful data and additionally in `doc_sha256` referenced. The event hash goes into the Merkle tree of the tag seal → PPC seals → Repository `ppcshop-siegel`. All types are information (`nur_information`), payload canonically without floating point, `event_id` as UUID v5 of type, reference and content (same proof = no second event):

| Typ | Reference | Contents | `doc_sha256` |
|---|---|---|---|
| `COMPLIANCE_GEPRUEFT` | `ARTIKEL:{gtin}` | gtin, cce_hash, land, ample (green/yellow/red), regulation, engine, regulation | CCE hash |
| `VERPACKUNG_BEWERTET` | `SENDUNG:{nr}` | send, cardboard, empty space_promille, art24_intention, deviation_enlightening | – |
| `EPR_GEBUCHT` | `SENDUNG:{nr}` | transmission, country, material, programme | – |
| `EPR_MONATSBELEG` | `EPR:{JJJJ-MM}` | period, document_sha256, sum_sha256 | Total |
| `MELDUNG_ENTWURF` | `MELDUNG:{kennung}` | gtin, identification, stage, design_sha256 | Draft |
| `MELDUNG_ABGESCHICKT` | `MELDUNG:{kennung}` | gtin, identifier, level, sent_sha256, entry confirmation | Content sent |
| `NACHWEIS_ERFASST` | `ARTIKEL:{gtin}` | gtin, species (sbom, sd_jwt, zk), sha256 | Proof |
 Weg 2: `TransparencySealPort` with `PpcSealServiceProxy` in CRADiPa (`POST https://seals.ppc.at/v1/hashes`). Storage at least 10 years.
* SD-09: The shop's MCP server is enough `cradipa_validate_gtin`, `cradipa_evaluate_product`, `cradipa_assess_ppwr_carton`, `cradipa_generate_dpp_qr` read only, with the admin level of the caller. No writing call via MCP.

Both are built with the respective stage (Ch. 50 §7); the paths are already fixed here.

## 8 Findings from the contract test

| Nr. | Findings | Follow us in the shop |
|---|---|---|
| CR-01 | `cradipa-edge` does not check the application yet | Shop sends the heads anyway; productive only after repair |
| CR-02 | fixed development key without `CRADIPA_ISSUER_SEED_HEX` | productive only after repair |
| CR-08 (new) | `POST /api/v1/epr/record` rated `Idempotency-Key` not off; sent twice = double mass (tested on 10.12.2026) | Shop never repeats EPR bookings |
| CR-09 (new) | Answer given by `/api/v1/ppwr/assess` contains no volumes (only `empty_space_pct`) | Shop stores only the percentage; volumes for the proof would be helpful |

CR-03 to CR-07 see ShopPlan, chap. 50 §5.

## 9 versions

* Version 1 (10.12.2026, PPCShop 0.4.0): first version according to chapter 50 of Plan 1.0.26 and the Memo 01 of Antigravity; tested against CRADiPa 245668c.
* Version 2 (10.12.2026, PPCShop 0.4.1): SD-08 way 1 with the seven journal event types (§7).

Co-author: OpenAI Codex
