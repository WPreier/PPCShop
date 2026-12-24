# Vertrag PPCShop ↔ CRADiPa (SD-04 bis SD-09)

Fassung 2 · 10.12.2026 · PPCShop 0.4.1 · CRADiPa `main` 245668c (Workspace 0.9.0)

Dies ist der **gültige Vertrag** zwischen PPCShop und CRADiPa (Entscheidung O-105, ShopPlan Kap. 50). CRADiPa verweist in seinem Handbuch auf diese Datei. Jede Änderung bekommt eine neue Fassung hier und einen Eintrag im CHANGELOG beider Repositories. Umsetzung auf Shop-Seite: Crate `crates/ppc-cradipa`.

Anders als bei SD-01 bis SD-03 gibt es **keinen Simulator**: CRADiPa ist offen und lokal lauffähig. `ci/cradipa-test.sh` baut `cradipa-edge` auf dem festen Commit oben und spielt SD-04 bis SD-07 durch (CI-Job `cradipa`). Ein neuer CRADiPa-Stand wird erst nach grünem Lauf eingetragen.

## 1 Aufbau und Netz

* `cradipa-edge` läuft als eigener Dienst (O-104) in der Netzzone Kern neben `ppc-core`, gebunden an `127.0.0.1` oder das interne Netz. **Kein öffentlicher Weg** zu CRADiPa; Öffentliches erzeugt `ppc-sitegen` statisch (SD-07).
* Speicher von CRADiPa: eigenes Schema `cradipa` mit Rolle `cradipa_app` oder eigene SQLite-Datei mit täglicher Sicherung (CR-05). Kein Zugriff auf Schemas des Shops.
* Zeitgrenzen des Shops: 5 s je Anfrage, Packplatz (SD-05 PPWR) 2 s.
* Wiederholung: bis zu 3-mal nach 200, 400, 800 ms bei Verbindungsfehler, Zeitüberschreitung oder HTTP 502/503/504, jedes Mal mit neuer Zeit und Nonce. **Ausnahme `POST /api/v1/epr/record`: keine Wiederholung**, bis CRADiPa `Idempotency-Key` auswertet (CR-08).
* Ausfall von CRADiPa: Bestellungen laufen weiter. Produktseiten nutzen den zuletzt gespeicherten Pass mit Datum (Zwischenspeicher in `ppc-cradipa`), der Packplatz fällt auf „Karton manuell wählen, Leerraum nachmessen“ zurück, EPR-Buchungen werden zur Nachbuchung markiert.

## 2 Anmeldung HMAC v1 (beide Richtungen)

Aufbau wie SD-01 ([signierdienst.md](signierdienst.md)), nur die erste Zeile der Signierzeile ist eine andere, damit eine Signatur für den einen Dienst nie beim anderen gilt.

| Kopf | Inhalt |
|---|---|
| `PPC-Client` | Kennung: `ppcshop` (Shop → CRADiPa), `cradipa` (CRADiPa → Shop) |
| `PPC-Zeit` | Unix-Sekunden, höchstens ±120 s Abweichung |
| `PPC-Nonce` | 32 Hex-Zeichen (Kleinbuchstaben), je Client nur einmal innerhalb des Zeitfensters |
| `PPC-Signatur` | HMAC-SHA256 (hex) über die Signierzeile |

Signierzeile (Zeilenende `\n`, kein Zeilenende am Schluss):

```
PPC-CRADIPA-v1
<METHODE>
<PFAD mit Abfrageteil genau wie gesendet>
<Client>
<Zeit>
<Nonce>
<SHA-256 des Körpers, hex; leerer Körper = e3b0c442…b855>
```

* Je Richtung ein eigenes Geheimnis, mindestens 32 Bytes, aus der Geheimnisablage des Betriebs.
* Ablehnung immer mit **401** und kurzem Grund ohne Geheimnisse (`Anmeldung fehlt`, `Anmeldung ungültig`, `Zeit außerhalb des Fensters`, `Nonce ungültig`, `Nonce schon verwendet`).
* Ohne Anmeldung bleibt nur `GET /health`.
* Referenz für die Prüfung: `ppc_cradipa::katalog::Pruefer` (dieselben Regeln für die Middleware in `cradipa-edge`, Befund CR-01).

Testvektor (Geheimnis 32 Bytes `0x07`):

| Feld | Wert |
|---|---|
| Methode, Pfad | `GET`, `/api/v1/epr/summary?period=2027-01` |
| Client, Zeit, Nonce | `ppcshop`, `1800000000`, `00112233445566778899aabbccddeeff` |
| Körper | leer |
| HMAC | `1b687fecc198654d7feb618a045740473cf9adca1cf156143c7fbc4e9f833cf6` |

Schreibende Aufrufe tragen zusätzlich `Idempotency-Key` (SD-04: CCE-Hash; SD-05 EPR: `<Sendung>:<Materialcode>`).

## 3 SD-04 Produktdaten

**Push** bei jeder Freigabe oder Änderung eines Artikels:

1. `POST /api/v1/products`, Körper = CCE v0.1 (`schemas/cce-v0.1.schema.json` in CRADiPa). Antwort 201 `{"status":"stored","gtin":…}`.
2. Je Zielland `GET /api/v1/products/{gtin}?country=AT&date=JJJJ-MM-TT`. Antwort `{"envelope":…, "policy_decision":{engine_id, policy_pack_version, overall, findings[]}, "registry_status":…}`. Der Shop prüft, dass `envelope` genau dem gesendeten Umschlag entspricht.

* Ampel `red` sperrt den Verkauf in dieses Land, `yellow` erzeugt eine Admin-Aufgabe (Kap. 48), `green` gibt frei.
* Journal `COMPLIANCE_GEPRUEFT`: GTIN, CCE-Hash, `policy_pack_version`, Land, Ampel, Regel-IDs. Beim Nachweis je Artikel (Migration 0025) zusätzlich Artikelnummer, Revision, Prüfzeit und Gültigkeit.
* **CCE-Hash v1** = SHA-256 (hex) über die kompakte JSON-Darstellung des Umschlags in Schemareihenfolge, wie gesendet (Gleitkomma nach serde_json/ryu). Er steht im Journal und im Siegellog (SD-08).

Abbildung Shop → CCE (Umsetzung `ppc_cradipa::abbildung`):

| CCE | Shop |
|---|---|
| `id` | `urn:cradipa:cce:ppcshop:{gtin}` |
| `product_identity.gs1_digital_link` | `https://ppcshop.at/01/{gtin14}` |
| `product_identity.granularity` | `model` (Seriennummern bleiben im Shop) |
| `product_identity.shop_role` | Rolle aus `hersteller.modell` |
| Massen, Maße | ganze Gramm und Millimeter im Shop, im Umschlag als Zahl |
| `recycled_content_pct` | Promille im Shop → Prozent mit einer Nachkommastelle |
| `capacity_wh` | mWh im Shop → Wh |
| `weee_applicable` | wahr, wenn mindestens ein Land in `weee_registered_countries` |
| `vex_status` ohne Bewertung | `{"standard":"none","last_checked":null,"active_exploited_cves":0,"advisory_feed_uri":null}` |
| `trust_tier` | `tier_1_manufacturer_signed` nach Prüfung der Herstellerangaben (Admin-Stufe 2), sonst `tier_0_unverified_draft` |
| `attestation_mode` | `none` (Nachweise stellt CRADiPa aus) |

**Pull zum Abgleich:** CRADiPa holt nachts `GET /api/v1/compliance/katalog` vom Shop, angemeldet als `cradipa`. Antwort `{"envelope_version":"0.1.0","etag":…,"count":n,"products":[CCE…]}` und Kopf `ETag`. `etag` = SHA-256 über die Zeilen `gtin:cce-hash\n`, nach GTIN sortiert. Mit `If-None-Match: "<etag>"` antwortet der Shop 304 ohne Körper. Auf CRADiPa-Seite: Adapter `PpcShopCatalogSource` (Bitte an Antigravity).

## 4 SD-05 Packplatz und EPR

* `POST /api/v1/ppwr/assess` `{"carton_id", "carton_inner_mm":{l,w,h}|null, "sales_boxes":[{l,w,h}]}` → `{"carton_id","empty_space_pct","compliant_art24"}`. Abweichung vom Ergebnis nur mit Begründung (Admin-Stufe 1), Journal `VERPACKUNG_BEWERTET`.
* `POST /api/v1/epr/record` `{"booked_date":"JJJJ-MM-TT","destination_country_iso2","material_code","mass_grams"}` → 201. Je Sendung und Material eine Buchung.
* `GET /api/v1/epr/summary?period=JJJJ-MM` → `{"period_filter","totals_grams":{Land:{Material:Gramm}}}`. Daraus macht der Shop den Monatsbeleg (PDF/A, Kap. 23) und siegelt ihn.
* Bitte an Antigravity: Kundenart (Haushalt/gewerblich), Rücknahme-Abzug und `Idempotency-Key` in `EprLedger` (CR-08).

## 5 SD-06 Überwachung und Meldungen

* `GET /api/v1/monitoring/scan` täglich und bei neuem Feed-Eintrag → `{"feeds_scanned","match_count","matches":[…]}`. Treffer werden Vorgänge (SW-01, H-03).
* `POST /api/v1/monitoring/enisa-draft` `{"gtin","vulnerability_id","detected_at_utc","stage":"early_warning24h|notification72h|final_report14d","actively_exploited","affected_member_states","summary"}` → Entwurf mit Fristen. Der Shop setzt die Melde-Uhren, zeigt den Entwurf; abgeschickt wird nur durch Wolfgang (Stufe 3). Journal `MELDUNG_ENTWURF`, `MELDUNG_ABGESCHICKT`.

## 6 SD-07 Öffentliche Seiten (statisch)

* `ppc-sitegen` holt beim Erzeugen `GET /api/v1/public/passport/{gtin}?country=AT&lang=de` und rendert Pflichtblöcke und QR-SVG statisch. Antwortfelder: `gtin, product_name, mpn, gs1_digital_link, qr_svg, country_iso2, lang, policy_decision, cra, dpp, ppwr, gpsr` (Umsetzung `ppc_cradipa::antworten::Pass`; zusätzliche Felder werden geduldet).
* Nicht veröffentlicht wird bei Ampel Rot, fehlendem Hersteller, fehlender Herstelleranschrift oder fehlendem Support-Ende bei CRA-Produkten (`Pass::veroeffentlichbar`).
* Zusätzlich statisch auf derselben Herkunft: `/pass/{gtin}.json`, `/01/{gtin14}`.
* `<cradipa-passport>` nur als Verbesserung, nach CR-06 und CR-07.

## 7 SD-08 Siegel und SD-09 MCP

* SD-08 Weg 1 (umgesetzt in 0.4.1, `ppc_cradipa::journal`, Migration 0006): jeder Nachweis wird ein Journal-Ereignis, der Dateihash ist bei Dokumentbezug in den kanonischen Nutzdaten gebunden und zusätzlich in `doc_sha256` referenziert. Der Ereignishash geht in den Merkle-Baum des Tagessiegels → PPC-Seals → Repository `ppcshop-seal`. Alle Typen sind reine Information (`nur_information`), Nutzlast kanonisch ohne Gleitkomma, `event_id` als UUID v5 aus Typ, Referenz und Inhalt (gleicher Nachweis = kein zweites Ereignis):

| Typ | Referenz | Inhalt | `doc_sha256` |
|---|---|---|---|
| `COMPLIANCE_GEPRUEFT` | `ARTIKEL:{gtin}` | gtin, cce_hash, land, ampel (gruen/gelb/rot), regelstand, engine, regeln; je Artikel auch artikelnummer, revision, geprueft, gueltig_bis | CCE-Hash |
| `VERPACKUNG_BEWERTET` | `SENDUNG:{nr}` | sendung, karton, leerraum_promille, art24_eingehalten, abweichung_begruendung | – |
| `EPR_GEBUCHT` | `SENDUNG:{nr}` | sendung, land, material, gramm | – |
| `EPR_MONATSBELEG` | `EPR:{JJJJ-MM}` | periode, beleg_sha256, summe_sha256 | Beleg, Summe |
| `MELDUNG_ENTWURF` | `MELDUNG:{kennung}` | gtin, kennung, stufe, entwurf_sha256 | Entwurf |
| `MELDUNG_ABGESCHICKT` | `MELDUNG:{kennung}` | gtin, kennung, stufe, gesendet_sha256, eingangsbestaetigung | gesendeter Inhalt |
| `NACHWEIS_ERFASST` | `ARTIKEL:{gtin}` | gtin, art (sbom, sd_jwt, zk), sha256 | Nachweis |
 Weg 2: `TransparencySealPort` mit `PpcSealServiceProxy` in CRADiPa (`POST https://seals.ppc.at/v1/hashes`). Aufbewahrung mindestens 10 Jahre.
* SD-09: Der MCP-Server des Shops reicht `cradipa_validate_gtin`, `cradipa_evaluate_product`, `cradipa_assess_ppwr_carton`, `cradipa_generate_dpp_qr` nur lesend weiter, mit der Admin-Stufe des Aufrufers. Kein schreibender Aufruf über MCP.

Beides wird mit der jeweiligen Stufe gebaut (Kap. 50 §7); die Pfade sind hier schon fest.

## 8 Befunde aus dem Vertragstest

| Nr. | Befund | Folge im Shop |
|---|---|---|
| CR-01 | `cradipa-edge` prüft die Anmeldung noch nicht | Shop sendet die Köpfe trotzdem; produktiv erst nach Behebung |
| CR-02 | fester Entwicklungs-Schlüssel ohne `CRADIPA_ISSUER_SEED_HEX` | produktiv erst nach Behebung |
| CR-08 (neu) | `POST /api/v1/epr/record` wertet `Idempotency-Key` nicht aus; zweimal gesendet = doppelte Masse (geprüft am 10.12.2026) | Shop wiederholt EPR-Buchungen nie |
| CR-09 (neu) | Antwort von `/api/v1/ppwr/assess` enthält keine Volumina (nur `empty_space_pct`) | Shop speichert nur den Prozentwert; Volumina für den Nachweis wären hilfreich |

CR-03 bis CR-07 siehe ShopPlan Kap. 50 §5.

## 9 Fassungen

* Fassung 1 (10.12.2026, PPCShop 0.4.0): erste Fassung nach Kap. 50 des Plans 1.0.26 und dem Memo 01 von Antigravity; gegen CRADiPa 245668c getestet.
* Fassung 2 (10.12.2026, PPCShop 0.4.1): SD-08 Weg 1 mit den sieben Journal-Ereignistypen (§7).

Co-Autor: OpenAI Codex
