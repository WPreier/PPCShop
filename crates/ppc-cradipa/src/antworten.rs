//! Antworten von `cradipa-edge`, so weit der Shop sie auswertet. Unbekannte
//! Felder werden hier geduldet (CRADiPa darf Antworten erweitern).

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

/// Compliance-Ampel.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Ampel {
    Green,
    Yellow,
    Red,
}

/// Einzelbefund einer Regel (z. B. `CRA-001`, `PPWR-DE-01`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Befund {
    pub rule_id: String,
    pub regulation: String,
    pub severity: Ampel,
    pub message: String,
}

/// Ergebnis der Regelprüfung eines Umschlags.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Entscheidung {
    pub engine_id: String,
    /// Regelstand, z. B. `eu-core-2026.12`; kommt ins Journal.
    pub policy_pack_version: String,
    pub overall: Ampel,
    pub findings: Vec<Befund>,
}

impl Entscheidung {
    /// Rot sperrt den Verkauf in das geprüfte Land (Kap. 44 §1).
    pub fn sperrt_verkauf(&self) -> bool {
        self.overall == Ampel::Red
    }
}

/// Antwort auf `GET /api/v1/products/{gtin}`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Produktstand {
    pub envelope: crate::cce::Umschlag,
    pub policy_decision: Entscheidung,
    #[serde(default)]
    pub registry_status: serde_json::Value,
}

/// Öffentliche Projektion (`GET /api/v1/public/passport/{gtin}`), Grundlage
/// der statischen Pflichtblöcke von `ppc-sitegen` (SD-07).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Pass {
    pub gtin: String,
    pub product_name: String,
    pub mpn: Option<String>,
    pub gs1_digital_link: String,
    /// QR-Code als SVG (EN 18220); wird beim Erzeugen der Seite eingebettet.
    pub qr_svg: String,
    pub country_iso2: String,
    pub lang: String,
    pub policy_decision: Entscheidung,
    pub cra: PassCra,
    pub dpp: PassDpp,
    pub ppwr: PassPpwr,
    pub gpsr: PassGpsr,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PassCra {
    pub applicable: bool,
    pub category: String,
    pub ce_marked: Option<bool>,
    pub support_period_end: Option<String>,
    pub active_exploited_cves: u32,
    pub sbom_commitment_sha256: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct PassDpp {
    pub espr_scope: String,
    pub eu_dpp_registry_uid: Option<String>,
    pub contains_battery: bool,
    pub battery_type: Option<String>,
    pub user_replaceable_art11: Option<bool>,
    pub eprel_id: Option<String>,
    pub repairability_score_fr: Option<f64>,
    pub spare_parts_years: Option<u32>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PassPpwr {
    pub material_codes: Vec<String>,
    pub country_sorting_label: Option<String>,
    pub all_sorting_labels: BTreeMap<String, String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PassGpsr {
    pub manufacturer_name: String,
    pub manufacturer_country: String,
    pub manufacturer_address: Option<String>,
    pub manufacturer_contact: Option<String>,
    pub eu_responsible_name: Option<String>,
    pub eu_responsible_address: Option<String>,
    pub eu_responsible_contact: Option<String>,
    pub warnings: Vec<String>,
}

impl Pass {
    /// Pflichtblöcke vollständig und nicht Rot? Sonst veröffentlicht
    /// `ppc-sitegen` die Seite nicht (SD-07, Kap. 03).
    pub fn veroeffentlichbar(&self) -> Result<(), String> {
        if self.policy_decision.sperrt_verkauf() {
            return Err(format!("{}: Ampel Rot", self.gtin));
        }
        if self.gpsr.manufacturer_name.trim().is_empty() {
            return Err(format!("{}: Hersteller fehlt (GPSR)", self.gtin));
        }
        if self.gpsr.manufacturer_address.is_none() && self.gpsr.manufacturer_contact.is_none() {
            return Err(format!(
                "{}: Herstelleranschrift fehlt (GPSR Art. 9)",
                self.gtin
            ));
        }
        if self.cra.applicable && self.cra.support_period_end.is_none() {
            return Err(format!("{}: Support-Zeitraum fehlt (CRA)", self.gtin));
        }
        Ok(())
    }
}

/// Anfrage `POST /api/v1/ppwr/assess` (Packplatz, SD-05).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct PpwrAnfrage {
    pub carton_id: String,
    pub carton_inner_mm: Option<crate::cce::Masse>,
    pub sales_boxes: Vec<crate::cce::Masse>,
}

/// Antwort `POST /api/v1/ppwr/assess` (`PackagingEvaluationDto` in CRADiPa).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct PpwrBewertung {
    pub carton_id: String,
    /// Leerraum in Prozent; Füllmaterial zählt als Leerraum.
    pub empty_space_pct: f64,
    /// Grenze 50 % nach PPWR Art. 24 eingehalten?
    pub compliant_art24: bool,
}

/// Buchung `POST /api/v1/epr/record` (je Sendung und Material, SD-05).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct EprBuchung {
    /// `JJJJ-MM-TT`
    pub booked_date: String,
    pub destination_country_iso2: String,
    /// z. B. `PAP 20`, `LDPE 04`
    pub material_code: String,
    pub mass_grams: f64,
}

/// Antwort `GET /api/v1/epr/summary`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct EprSumme {
    pub period_filter: Option<String>,
    /// Gramm je Land und Material, so wie CRADiPa sie liefert.
    pub totals_grams: serde_json::Value,
}

/// Meldestufe nach CRA Art. 14.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum Meldestufe {
    #[serde(rename = "early_warning24h")]
    Fruehwarnung24h,
    #[serde(rename = "notification72h")]
    Meldung72h,
    #[serde(rename = "final_report14d")]
    Abschluss14d,
}

/// Anfrage `POST /api/v1/monitoring/enisa-draft` (SD-06).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct EnisaAnfrage {
    pub gtin: String,
    pub vulnerability_id: String,
    /// RFC 3339, UTC
    pub detected_at_utc: String,
    pub stage: Meldestufe,
    pub actively_exploited: bool,
    pub affected_member_states: Vec<String>,
    pub summary: String,
}
