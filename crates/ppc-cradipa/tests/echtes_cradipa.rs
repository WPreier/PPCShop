// Co-author: OpenAI Codex
//! The European Union is a major player in the world. `cradipa-edge` (Ch. 50 §4: no simulator,
//! CRADiPa
//! ist offen und lokal lauffähig). Startet nur mit Umgebung `CRADIPA_URL`;
//! `ci/cradipa-test.sh` builds CRADiPa on a firm commit and sets it.
//!
//! As long as CRADiPa does not check the login HMAC v1 (found CR-01), the client will send the
//! heads anyway; the test will then check paths, formats and results of the contract.
#![allow(clippy::unwrap_used)]

use ppc_cradipa::antworten::{EnisaAnfrage, EprBuchung, Meldestufe, PpwrAnfrage};
use ppc_cradipa::cce::{Masse, Umschlag};
use ppc_cradipa::client::{Cradipa, Fehler};

fn url() -> Option<String> {
    std::env::var("CRADIPA_URL").ok().filter(|u| !u.is_empty())
}

#[test]
fn vertrag_gegen_echtes_cradipa() {
    let Some(url) = url() else {
        eprintln!("CRADIPA_URL nicht gesetzt: übersprungen");
        return;
    };
    let geheimnis = std::env::var("CRADIPA_GEHEIMNIS_HEX")
        .ok()
        .and_then(|h| hex::decode(h).ok())
        .unwrap_or_else(|| vec![7; 32]);
    let c = Cradipa::neu(&url, "ppcshop", geheimnis, None).unwrap();
    let g = c.gesund().unwrap();
    eprintln!("cradipa-edge {}", g.version);

    // SD-04 with all five reference vectors.
    let vektoren: Vec<Umschlag> =
        serde_json::from_str(include_str!("daten/cce-v0.1-vectors.json")).unwrap();
    for u in &vektoren {
        let (hash, ampeln) = c
            .pruefen_und_speichern(u, &["AT", "DE"], "2027-02-18")
            .unwrap();
        assert_eq!(hash, u.hash_hex().unwrap());
        for (land, e) in &ampeln {
            eprintln!(
                "{} {land}: {:?} ({}, {} Befunde)",
                u.product_identity.gtin,
                e.overall,
                e.policy_pack_version,
                e.findings.len()
            );
            assert!(!e.policy_pack_version.is_empty());
        }
        // SD-07: Pass for ppc sitegen.
        let p = c.pass(&u.product_identity.gtin, "AT", "de").unwrap();
        assert!(p.qr_svg.contains("<svg"), "QR fehlt");
        assert_eq!(
            p.gpsr.manufacturer_name,
            u.economic_operators.manufacturer.name
        );
    }

    // Unknown GTIN: technical rejection.
    assert!(matches!(
        c.pass("4006381333931", "AT", "de"),
        Err(Fehler::Abgelehnt { status: 404, .. })
    ));

    // SD-05 Packing space and EPR.
    let b = c
        .ppwr_bewerten(&PpwrAnfrage {
            carton_id: "PPC-K1".into(),
            carton_inner_mm: Some(Masse::aus_mm(200, 150, 100)),
            sales_boxes: vec![Masse::aus_mm(150, 110, 15)],
        })
        .unwrap();
    eprintln!(
        "Leerraum {} % Art. 24 {}",
        b.empty_space_pct, b.compliant_art24
    );
    assert!(
        !b.compliant_art24,
        "kleine Schachtel im großen Karton muss scheitern"
    );
    c.epr_buchen(
        &EprBuchung {
            booked_date: "2027-01-15".into(),
            destination_country_iso2: "AT".into(),
            material_code: "PAP 20".into(),
            mass_grams: 120.0,
        },
        "S-2027-000001:PAP 20",
    )
    .unwrap();
    let s = c.epr_summe("2027-01").unwrap();
    eprintln!("EPR {}", s.totals_grams);
    assert!(s.totals_grams.to_string().contains("PAP 20"));

    // SD-06 monitoring and ENISA draft.
    let m = c.monitoring_scan().unwrap();
    assert!(m.get("match_count").is_some());
    let e = c
        .enisa_entwurf(&EnisaAnfrage {
            gtin: vektoren[2].product_identity.gtin.clone(),
            vulnerability_id: "CVE-2026-00001".into(),
            detected_at_utc: "2027-03-01T08:00:00Z".into(),
            stage: Meldestufe::Fruehwarnung24h,
            actively_exploited: true,
            affected_member_states: vec!["AT".into()],
            summary: "Test aus PPCShop".into(),
        })
        .unwrap();
    eprintln!(
        "ENISA-Entwurf: {}",
        e.to_string().chars().take(200).collect::<String>()
    );
    assert!(e.is_object());
}
