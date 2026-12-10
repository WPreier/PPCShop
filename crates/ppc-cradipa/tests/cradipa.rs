//! Tests von `ppc-cradipa`: CCE-Referenzvektoren von CRADiPa, Anmeldung
//! HMAC v1 in beide Richtungen, Wiederholung, Rückfall und Katalog-API.
//! Der Gegendienst hier ist ein kleiner Nachbau mit dem Vertrag; der Lauf
//! gegen das echte `cradipa-edge` steht in `ci/cradipa-test.sh`.
#![allow(clippy::unwrap_used)]

use std::collections::HashMap;
use std::sync::{Arc, Mutex};

use ppc_cradipa::PROTOKOLL;
use ppc_cradipa::antworten::{Ampel, PpwrAnfrage};
use ppc_cradipa::cce::{Masse, Umschlag};
use ppc_cradipa::client::{Cradipa, Fehler};
use ppc_cradipa::katalog::{self, Pruefer};
use ppc_cradipa::zwischenspeicher::{Quelle, Zwischenspeicher};
use ppc_signer::protokoll::{hmac_hex, signierzeile, signierzeile_fuer};
use serde_json::{Value, json};
use sha2::{Digest, Sha256};

const VEKTOREN: &str = include_str!("daten/cce-v0.1-vectors.json");
const VEKTOREN_SHA256: &str = "3e30dc36abca46c9723dce2467af51457e80b1ebcd2c46e7b6573b40a56ed921";
const GEHEIMNIS: [u8; 32] = [7; 32];

fn vektoren() -> Vec<Umschlag> {
    serde_json::from_str(VEKTOREN).unwrap()
}

#[test]
fn cce_referenzvektoren() {
    assert_eq!(
        hex::encode(Sha256::digest(VEKTOREN.as_bytes())),
        VEKTOREN_SHA256
    );
    let roh: Vec<Value> = serde_json::from_str(VEKTOREN).unwrap();
    assert_eq!(roh.len(), 5);
    for r in roh {
        let u: Umschlag = serde_json::from_value(r.clone()).unwrap();
        u.pruefen().unwrap();
        assert_eq!(serde_json::to_value(&u).unwrap(), r, "{}", u.id);
        assert_eq!(u.hash_hex().unwrap().len(), 64);
    }
    // Unbekanntes Feld wird abgelehnt (additionalProperties: false).
    let mut r: Value = serde_json::from_str::<Vec<Value>>(VEKTOREN)
        .unwrap()
        .remove(0);
    r["product_identity"]["farbe"] = json!("rot");
    assert!(serde_json::from_value::<Umschlag>(r).is_err());
}

#[test]
fn signierzeile_testvektor() {
    // Festwert für die Gegenseite (docs/schnittstellen/cradipa.md §2).
    let z = signierzeile_fuer(
        PROTOKOLL,
        "GET",
        "/api/v1/epr/summary?period=2027-01",
        "ppcshop",
        1_800_000_000,
        "00112233445566778899aabbccddeeff",
        b"",
    );
    assert_eq!(
        z,
        "PPC-CRADIPA-v1\nGET\n/api/v1/epr/summary?period=2027-01\nppcshop\n1800000000\n00112233445566778899aabbccddeeff\ne3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855"
    );
    assert_eq!(
        hmac_hex(&GEHEIMNIS, &z),
        include_str!("daten/hmac-testvektor.txt").trim()
    );
}

/// Methode, Pfad, `Idempotency-Key` je Aufruf.
type Aufrufe = Arc<Mutex<Vec<(String, String, Option<String>)>>>;

/// Nachbau von `cradipa-edge` mit Anmeldung nach dem Vertrag.
struct Nachbau {
    adresse: String,
    aufrufe: Aufrufe,
}

fn nachbau(ausfaelle_vor_erfolg: usize) -> Nachbau {
    let server = tiny_http::Server::http("127.0.0.1:0").unwrap();
    let adresse = format!("http://{}", server.server_addr().to_ip().unwrap());
    let aufrufe: Aufrufe = Arc::new(Mutex::new(Vec::new()));
    let a2 = aufrufe.clone();
    std::thread::spawn(move || {
        let mut pruefer =
            Pruefer::neu(PROTOKOLL, vec![("ppcshop".into(), GEHEIMNIS.to_vec())]).unwrap();
        let mut speicher: HashMap<String, Value> = HashMap::new();
        let mut ausfaelle = ausfaelle_vor_erfolg;
        for mut rq in server.incoming_requests() {
            let mut body = Vec::new();
            rq.as_reader().read_to_end(&mut body).unwrap();
            let methode = rq.method().as_str().to_string();
            let pfad = rq.url().to_string();
            let koepfe: HashMap<String, String> = rq
                .headers()
                .iter()
                .map(|h| {
                    (
                        h.field.as_str().as_str().to_ascii_lowercase(),
                        h.value.as_str().to_string(),
                    )
                })
                .collect();
            a2.lock().unwrap().push((
                methode.clone(),
                pfad.clone(),
                koepfe.get("idempotency-key").cloned(),
            ));
            let kopf = |n: &str| koepfe.get(&n.to_ascii_lowercase()).cloned();
            let jetzt = jiff::Timestamp::now().as_second();
            let (s, b): (u16, Value) = if ausfaelle > 0 {
                ausfaelle -= 1;
                (503, json!({"error": "busy"}))
            } else if let Err((s, t)) = pruefer.pruefen(&methode, &pfad, &kopf, &body, jetzt) {
                (s, json!({ "fehler": t }))
            } else {
                let ohne = pfad.split('?').next().unwrap_or_default().to_string();
                let ampel = json!({"engine_id": "nachbau", "policy_pack_version": "eu-core-2026.12", "overall": "yellow",
                    "findings": [{"rule_id": "TRUST-001", "regulation": "CRA", "severity": "yellow", "message": "Entwurf"}]});
                match (methode.as_str(), ohne.as_str()) {
                    ("GET", "/health") => (
                        200,
                        json!({"status": "ok", "service": "cradipa-edge", "version": "0.9.0", "adapters": {}}),
                    ),
                    ("POST", "/api/v1/products") => {
                        let v: Value = serde_json::from_slice(&body).unwrap();
                        let g = v["product_identity"]["gtin"].as_str().unwrap().to_string();
                        speicher.insert(g.clone(), v);
                        (201, json!({"status": "stored", "gtin": g}))
                    }
                    ("GET", p) if p.starts_with("/api/v1/products/") => {
                        match speicher.get(&p["/api/v1/products/".len()..]) {
                            Some(e) => (
                                200,
                                json!({"envelope": e, "policy_decision": ampel, "registry_status": null}),
                            ),
                            None => (404, json!({"error": "unbekannt"})),
                        }
                    }
                    ("GET", p) if p.starts_with("/api/v1/public/passport/") => {
                        match speicher.get(&p["/api/v1/public/passport/".len()..]) {
                            Some(e) => (
                                200,
                                json!({
                                    "gtin": e["product_identity"]["gtin"], "product_name": e["product_identity"]["name"],
                                    "mpn": e["product_identity"]["mpn"], "gs1_digital_link": e["product_identity"]["gs1_digital_link"],
                                    "qr_svg": "<svg/>", "country_iso2": "AT", "lang": "de", "policy_decision": ampel,
                                    "cra": {"applicable": false, "category": "not_applicable", "ce_marked": true, "support_period_end": null, "active_exploited_cves": 0, "sbom_commitment_sha256": null},
                                    "dpp": {"espr_scope": "not_in_scope", "eu_dpp_registry_uid": null, "contains_battery": false, "battery_type": null, "user_replaceable_art11": null, "eprel_id": null, "repairability_score_fr": null, "spare_parts_years": null},
                                    "ppwr": {"material_codes": ["PAP 21"], "country_sorting_label": null, "all_sorting_labels": {}},
                                    "gpsr": {"manufacturer_name": e["economic_operators"]["manufacturer"]["name"], "manufacturer_country": "DE", "manufacturer_address": "x", "manufacturer_contact": null,
                                             "eu_responsible_name": null, "eu_responsible_address": null, "eu_responsible_contact": null, "warnings": []},
                                    "neues_feld": 1
                                }),
                            ),
                            None => (404, json!({"error": "unbekannt"})),
                        }
                    }
                    ("POST", "/api/v1/ppwr/assess") => (
                        200,
                        json!({"carton_id": "K1", "empty_space_pct": 40.0, "compliant_art24": true}),
                    ),
                    ("POST", "/api/v1/epr/record") => (201, json!({"status": "recorded"})),
                    _ => (404, json!({"error": "unbekannt"})),
                }
            };
            let r = tiny_http::Response::from_string(b.to_string()).with_status_code(s);
            let _ = rq.respond(r);
        }
    });
    Nachbau { adresse, aufrufe }
}

fn client(adresse: &str, geheimnis: [u8; 32]) -> Cradipa {
    Cradipa::neu(adresse, "ppcshop", geheimnis.to_vec(), None)
        .unwrap()
        .ohne_warten()
}

#[test]
fn sd04_sd05_sd07_gegen_nachbau() {
    let n = nachbau(0);
    let c = client(&n.adresse, GEHEIMNIS);
    assert_eq!(c.gesund().unwrap().version, "0.9.0");
    let u = vektoren().remove(0);
    let (hash, ampeln) = c
        .pruefen_und_speichern(&u, &["AT", "DE"], "2027-02-18")
        .unwrap();
    assert_eq!(hash, u.hash_hex().unwrap());
    assert_eq!(ampeln.len(), 2);
    assert_eq!(ampeln[0].1.overall, Ampel::Yellow);
    assert!(!ampeln[0].1.sperrt_verkauf());
    let p = c.pass(&u.product_identity.gtin, "AT", "de").unwrap();
    p.veroeffentlichbar().unwrap();
    let b = c
        .ppwr_bewerten(&PpwrAnfrage {
            carton_id: "K1".into(),
            carton_inner_mm: Some(Masse::aus_mm(100, 100, 100)),
            sales_boxes: vec![Masse::aus_mm(150, 110, 15)],
        })
        .unwrap();
    assert!(b.compliant_art24);
    // Idempotenz-Schlüssel: CCE-Hash beim Speichern.
    let a = n.aufrufe.lock().unwrap().clone();
    assert!(a.iter().any(|(m, p, k)| m == "POST"
        && p == "/api/v1/products"
        && k.as_deref() == Some(hash.as_str())));
    // Unbekannte GTIN ist eine fachliche Ablehnung, kein Ausfall.
    let f = c.pass("4006381333931", "AT", "de").unwrap_err();
    assert!(matches!(f, Fehler::Abgelehnt { status: 404, .. }), "{f}");
    // Eingaben, die in den Pfad kämen, werden vorher geprüft.
    assert!(matches!(c.pass("123", "AT", "de"), Err(Fehler::Lokal(_))));
    assert!(matches!(c.epr_summe("2027-01&x=1"), Err(Fehler::Lokal(_))));
}

#[test]
fn falsches_geheimnis_wird_abgelehnt() {
    let n = nachbau(0);
    let c = client(&n.adresse, [8; 32]);
    assert!(matches!(
        c.gesund(),
        Err(Fehler::Abgelehnt { status: 401, .. })
    ));
}

#[test]
fn wiederholung_bei_503() {
    let n = nachbau(2);
    let c = client(&n.adresse, GEHEIMNIS);
    c.gesund().unwrap();
    assert_eq!(n.aufrufe.lock().unwrap().len(), 3);
    let n = nachbau(9);
    let c = client(&n.adresse, GEHEIMNIS);
    assert!(c.gesund().unwrap_err().ausfall());
    assert_eq!(n.aufrufe.lock().unwrap().len(), 4);
    // EPR-Buchung nie wiederholen (CR-08: sonst doppelt gezählt).
    let n = nachbau(1);
    let c = client(&n.adresse, GEHEIMNIS);
    let e = ppc_cradipa::antworten::EprBuchung {
        booked_date: "2027-01-15".into(),
        destination_country_iso2: "AT".into(),
        material_code: "PAP 20".into(),
        mass_grams: 120.0,
    };
    assert!(c.epr_buchen(&e, "S1:PAP 20").unwrap_err().ausfall());
    assert_eq!(n.aufrufe.lock().unwrap().len(), 1);
}

#[test]
fn rueckfall_auf_zwischenspeicher() {
    let ordner = std::env::temp_dir().join(format!("ppc-cradipa-test-{}", std::process::id()));
    let z = Zwischenspeicher::neu(&ordner).unwrap();
    let n = nachbau(0);
    let c = client(&n.adresse, GEHEIMNIS);
    let u = vektoren().remove(1);
    c.produkt_speichern(&u).unwrap();
    let g = &u.product_identity.gtin;
    let (p, q) = z.pass(&c, g, "AT", "de", 1000).unwrap();
    assert_eq!(q, Quelle::Frisch);
    // Dienst weg: freier Port ohne Zuhörer.
    let frei = std::net::TcpListener::bind("127.0.0.1:0")
        .unwrap()
        .local_addr()
        .unwrap();
    let weg = client(&format!("http://{frei}"), GEHEIMNIS);
    let (p2, q2) = z.pass(&weg, g, "AT", "de", 2000).unwrap();
    assert_eq!(p2, p);
    assert_eq!(q2, Quelle::Zwischenspeicher { seit: 1000 });
    // Ohne gespeicherten Stand bleibt es ein Ausfall.
    assert!(z.pass(&weg, g, "DE", "de", 2000).unwrap_err().ausfall());
    let _ = std::fs::remove_dir_all(&ordner);
}

fn angemeldet(
    protokoll: &str,
    geheimnis: &[u8],
    nonce: &str,
    zeit: i64,
) -> HashMap<String, String> {
    let zeile = if protokoll == PROTOKOLL {
        signierzeile_fuer(protokoll, "GET", katalog::PFAD, "cradipa", zeit, nonce, b"")
    } else {
        signierzeile("GET", katalog::PFAD, "cradipa", zeit, nonce, b"")
    };
    HashMap::from([
        ("PPC-Client".into(), "cradipa".into()),
        ("PPC-Zeit".into(), zeit.to_string()),
        ("PPC-Nonce".into(), nonce.into()),
        ("PPC-Signatur".into(), hmac_hex(geheimnis, &zeile)),
    ])
}

#[test]
fn katalog_api_fuer_cradipa() {
    let g = [9u8; 32];
    let mut p = Pruefer::neu(PROTOKOLL, vec![("cradipa".into(), g.to_vec())]).unwrap();
    let u = vektoren();
    let jetzt = 1_800_000_000;
    let k = angemeldet(PROTOKOLL, &g, &"a".repeat(32), jetzt);
    let (s, b, tag) = katalog::bearbeiten(
        &mut p,
        "GET",
        katalog::PFAD,
        &|n| k.get(n).cloned(),
        jetzt,
        &u,
    );
    assert_eq!(s, 200, "{b}");
    let v: Value = serde_json::from_str(&b).unwrap();
    assert_eq!(v["count"], 5);
    assert_eq!(v["etag"], tag.clone().unwrap());
    assert_eq!(
        serde_json::from_value::<Vec<Umschlag>>(v["products"].clone()).unwrap(),
        u
    );
    // Gleiche Nonce noch einmal: abgelehnt.
    let (s, ..) = katalog::bearbeiten(
        &mut p,
        "GET",
        katalog::PFAD,
        &|n| k.get(n).cloned(),
        jetzt,
        &u,
    );
    assert_eq!(s, 401);
    // If-None-Match mit aktuellem etag: 304.
    let mut k2 = angemeldet(PROTOKOLL, &g, &"b".repeat(32), jetzt);
    k2.insert("If-None-Match".into(), format!("\"{}\"", tag.unwrap()));
    let (s, b, _) = katalog::bearbeiten(
        &mut p,
        "GET",
        katalog::PFAD,
        &|n| k2.get(n).cloned(),
        jetzt,
        &u,
    );
    assert_eq!((s, b.as_str()), (304, ""));
    // Signatur nach SD-01 (PPC-SIGNER-v1) gilt hier nicht.
    let k3 = angemeldet("PPC-SIGNER-v1", &g, &"c".repeat(32), jetzt);
    let (s, ..) = katalog::bearbeiten(
        &mut p,
        "GET",
        katalog::PFAD,
        &|n| k3.get(n).cloned(),
        jetzt,
        &u,
    );
    assert_eq!(s, 401);
    // Zeit außerhalb von ±120 s.
    let k4 = angemeldet(PROTOKOLL, &g, &"d".repeat(32), jetzt - 121);
    let (s, ..) = katalog::bearbeiten(
        &mut p,
        "GET",
        katalog::PFAD,
        &|n| k4.get(n).cloned(),
        jetzt,
        &u,
    );
    assert_eq!(s, 401);
    // etag hängt nicht an der Reihenfolge.
    let mut r = vektoren();
    r.reverse();
    assert_eq!(katalog::etag(&r).unwrap(), katalog::etag(&u).unwrap());
    assert!(Pruefer::neu(PROTOKOLL, vec![("x".into(), vec![1; 31])]).is_err());
}
