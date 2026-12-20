// Co-author: OpenAI Codex
//! Figure Shop article → CCE v0.1 (SD-04, table in chapter 50 §4).
//!
//! The shop carries masses in grams and dimensions in millimeters as integers, percentages in
//! promille; floating point is only created in the envelope.

use std::collections::BTreeMap;

use crate::cce::{
    Akteur, Akteure, Batterie, CCE_VERSION, Cra, CraKategorie, Dokument, Dpp, EsprUmfang, Gpsr,
    Granularitaet, Komponente, Masse, Nachweisart, Produkt, Rolle, Sbom, Stufe, Text, Umschlag,
    Verpackung, Vertrauen, Vex,
};

/// Origin of public addresses (GS1 Digital Link on the shop domain).
pub const SHOP_BASIS: &str = "https://ppcshop.online";

/// A packaging component, as the shop manages it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ShopKomponente {
    pub materialcode: String,
    pub gramm: u32,
    /// Recyclate content in promille (0–1000).
    pub rezyklat_promille: Option<u16>,
}

/// What the shop knows about an item (Ch. 07 catalog, chap. 44 manufacturer file).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ShopArtikel {
    pub gtin: String,
    pub name: String,
    pub mpn: Option<String>,
    pub rolle: Rolle,
    pub hersteller: Akteur,
    pub eu_verantwortlich: Option<Akteur>,
    pub cra_anwendbar: bool,
    pub cra_kategorie: CraKategorie,
    pub ce: Option<bool>,
    pub konformitaet: Option<Dokument>,
    /// `JJJJ-MM-TT`
    pub support_ende: Option<String>,
    pub sbom: Option<Sbom>,
    pub vex: Option<Vex>,
    pub espr: EsprUmfang,
    pub batterie: Option<ShopBatterie>,
    pub eprel_id: Option<String>,
    pub ersatzteile_jahre: Option<u32>,
    pub weee_laender: Vec<String>,
    pub verpackung: Vec<ShopKomponente>,
    /// External dimensions of the sales packaging in mm (l, b, h).
    pub masse_mm: Option<(u32, u32, u32)>,
    pub verpackung_erklaerung: Option<Dokument>,
    pub sortierhinweise: BTreeMap<String, String>,
    pub warnhinweise: Vec<Text>,
    /// Manufacturer's specifications tested by admin (level 2)?
    pub angaben_geprueft: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ShopBatterie {
    pub typ: String,
    /// Capacity in mWh (full number in the shop).
    pub kapazitaet_mwh: Option<u32>,
    pub entnehmbar: Option<bool>,
    pub pass_uri: Option<String>,
}

fn promille_zu_prozent(p: u16) -> f64 {
    // 1000 promille = 100,0%; formed as decimal text so that no floating point invoice is
    // necessary.
    let text = format!("{}.{}", p / 10, p % 10);
    text.parse().unwrap_or_default()
}

fn mwh_zu_wh(m: u32) -> f64 {
    let text = format!("{}.{:03}", m / 1000, m % 1000);
    text.parse().unwrap_or_default()
}

/// Build the envelope. Error if mandatory information is missing that CRADiPa would otherwise
/// reject.
pub fn umschlag(a: &ShopArtikel) -> Result<Umschlag, String> {
    let Some(g14) = crate::gtin14(&a.gtin) else {
        return Err(format!("GTIN {} ungültig", a.gtin));
    };
    if a.name.trim().is_empty() {
        return Err(format!("{}: Name fehlt", a.gtin));
    }
    if a.verpackung.iter().any(|k| k.gramm == 0) {
        return Err(format!("{}: Verpackungskomponente mit 0 g", a.gtin));
    }
    if let Some((l, w, h)) = a.masse_mm
        && (l == 0 || w == 0 || h == 0)
    {
        return Err(format!("{}: Maße müssen > 0 mm sein", a.gtin));
    }
    if a.verpackung
        .iter()
        .any(|k| k.rezyklat_promille.is_some_and(|p| p > 1000))
    {
        return Err(format!("{}: Rezyklatanteil über 100 %", a.gtin));
    }
    let u = Umschlag {
        envelope_version: CCE_VERSION.into(),
        id: format!("urn:cradipa:cce:ppcshop:{}", a.gtin),
        product_identity: Produkt {
            gtin: a.gtin.clone(),
            name: a.name.clone(),
            mpn: a.mpn.clone(),
            gs1_digital_link: Some(format!("{SHOP_BASIS}/01/{g14}")),
            granularity: Granularitaet::Model,
            eu_dpp_registry_uid: None,
            shop_role: a.rolle,
        },
        economic_operators: Akteure {
            manufacturer: a.hersteller.clone(),
            eu_responsible_person: a.eu_verantwortlich.clone(),
        },
        cra_digital_security: Cra {
            applicable: a.cra_anwendbar,
            category: a.cra_kategorie,
            ce_marked: a.ce,
            eu_doc_ref: a.konformitaet.clone(),
            support_period_end: a.support_ende.clone(),
            sbom_commitment: a.sbom.clone(),
            vex_status: a.vex.clone().unwrap_or(Vex {
                standard: "none".into(),
                last_checked: None,
                active_exploited_cves: 0,
                advisory_feed_uri: None,
            }),
        },
        dpp_physical_circularity: Dpp {
            espr_scope: a.espr,
            battery_regulation: match &a.batterie {
                None => Batterie {
                    contains_battery: false,
                    battery_type: None,
                    capacity_wh: None,
                    user_replaceable_art11: None,
                    battery_passport_uri: None,
                },
                Some(b) => Batterie {
                    contains_battery: true,
                    battery_type: Some(b.typ.clone()),
                    capacity_wh: b.kapazitaet_mwh.map(mwh_zu_wh),
                    user_replaceable_art11: b.entnehmbar,
                    battery_passport_uri: b.pass_uri.clone(),
                },
            },
            eprel_id: a.eprel_id.clone(),
            repairability_score_fr: None,
            spare_parts_years: a.ersatzteile_jahre,
            weee_applicable: !a.weee_laender.is_empty(),
            weee_registered_countries: a.weee_laender.clone(),
        },
        ppwr_packaging: Verpackung {
            sales_packaging_components: a
                .verpackung
                .iter()
                .map(|k| Komponente {
                    material_code: k.materialcode.clone(),
                    mass_grams: f64::from(k.gramm),
                    recycled_content_pct: k.rezyklat_promille.map(promille_zu_prozent),
                })
                .collect(),
            dimensions_mm: a.masse_mm.map(|(l, w, h)| Masse::aus_mm(l, w, h)),
            ppwr_doc_ref: a.verpackung_erklaerung.clone(),
            sorting_labels: a.sortierhinweise.clone(),
        },
        gpsr_safety: Gpsr {
            warnings: a.warnhinweise.clone(),
        },
        trust_and_proofs: Vertrauen {
            // Geprüfte Herstellerangaben: Stufe 1 (Hersteller), sonst Entwurf;
            // CRADiPa keeps drafts in yellow (rule TRUST-001).
            trust_tier: if a.angaben_geprueft {
                Stufe::Hersteller
            } else {
                Stufe::Entwurf
            },
            attestation_mode: Nachweisart::None,
            verifiable_credential_jwt: None,
            zk_proof_ref: None,
        },
    };
    u.pruefen()?;
    Ok(u)
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used)]
    use super::*;

    pub(crate) fn beispiel() -> ShopArtikel {
        ShopArtikel {
            gtin: "4043619838691".into(),
            name: "USB-Kabel Typ-A auf C 0,5 m".into(),
            mpn: Some("83869".into()),
            rolle: Rolle::Distributor,
            hersteller: Akteur {
                name: "Beispiel GmbH".into(),
                country_iso2: "DE".into(),
                postal_address: Some("Musterweg 1, 10115 Berlin, DE".into()),
                electronic_address: Some("info@example.com".into()),
                eubw_did: None,
            },
            eu_verantwortlich: None,
            cra_anwendbar: false,
            cra_kategorie: CraKategorie::NotApplicable,
            ce: Some(true),
            konformitaet: None,
            support_ende: None,
            sbom: None,
            vex: None,
            espr: EsprUmfang::NotInScope,
            batterie: Some(ShopBatterie {
                typ: "portable".into(),
                kapazitaet_mwh: Some(1850),
                entnehmbar: Some(true),
                pass_uri: None,
            }),
            eprel_id: None,
            ersatzteile_jahre: None,
            weee_laender: vec!["AT".into(), "DE".into()],
            verpackung: vec![ShopKomponente {
                materialcode: "PAP 21".into(),
                gramm: 38,
                rezyklat_promille: Some(805),
            }],
            masse_mm: Some((150, 110, 15)),
            verpackung_erklaerung: None,
            sortierhinweise: [("AT".to_string(), "Altpapier".to_string())].into(),
            warnhinweise: vec![Text {
                lang: "de".into(),
                text: "Nicht knicken.".into(),
            }],
            angaben_geprueft: false,
        }
    }

    #[test]
    fn artikel_wird_umschlag() {
        let u = umschlag(&beispiel()).unwrap();
        let j = serde_json::to_value(&u).unwrap();
        assert_eq!(j["id"], "urn:cradipa:cce:ppcshop:4043619838691");
        assert_eq!(
            j["product_identity"]["gs1_digital_link"],
            "https://ppcshop.online/01/04043619838691"
        );
        assert_eq!(
            j["ppwr_packaging"]["sales_packaging_components"][0]["recycled_content_pct"],
            80.5
        );
        assert_eq!(
            j["dpp_physical_circularity"]["battery_regulation"]["capacity_wh"],
            1.85
        );
        assert_eq!(j["dpp_physical_circularity"]["weee_applicable"], true);
        assert_eq!(
            j["trust_and_proofs"]["trust_tier"],
            "tier_0_unverified_draft"
        );
        assert_eq!(j["cra_digital_security"]["vex_status"]["standard"], "none");
        // Hash is stable and depends on the content.
        let h = u.hash_hex().unwrap();
        assert_eq!(h, umschlag(&beispiel()).unwrap().hash_hex().unwrap());
        let mut b = beispiel();
        b.angaben_geprueft = true;
        assert_ne!(h, umschlag(&b).unwrap().hash_hex().unwrap());
    }

    #[test]
    fn fehlerhafte_artikel_werden_abgelehnt() {
        let mut a = beispiel();
        a.gtin = "4043619838692".into();
        assert!(umschlag(&a).is_err());
        let mut a = beispiel();
        a.verpackung[0].gramm = 0;
        assert!(umschlag(&a).is_err());
        let mut a = beispiel();
        a.masse_mm = Some((1, 0, 1));
        assert!(umschlag(&a).is_err());
        let mut a = beispiel();
        a.verpackung[0].rezyklat_promille = Some(1001);
        assert!(umschlag(&a).is_err());
        assert_eq!(promille_zu_prozent(1000), 100.0);
        assert_eq!(mwh_zu_wh(5), 0.005);
    }
}
