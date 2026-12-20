// Co-author: OpenAI Codex
//! CCE v0.1 (CRADiPa Compliance Envelope), field for field such as `schemas/cce-v0.1.schema.json`
//! in CRADiPa. Unknown fields are rejected (`additionalProperties: false`), missing values as
//! `null` so that reading and writing are lossless.
//!
//! Floating point numbers (mass, dimensions, capacity) are only transmitted, never calculated; the
//! shop performs these values as integers (grams, millimeters) and only converts here.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};

/// Supported version of the envelope.
pub const CCE_VERSION: &str = "0.1.0";

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Umschlag {
    pub envelope_version: String,
    pub id: String,
    pub product_identity: Produkt,
    pub economic_operators: Akteure,
    pub cra_digital_security: Cra,
    pub dpp_physical_circularity: Dpp,
    pub ppwr_packaging: Verpackung,
    pub gpsr_safety: Gpsr,
    pub trust_and_proofs: Vertrauen,
}

impl Umschlag {
    /// Checked "CCE-Hash v1: SHA-256 (hex) via the compact JSON representation in schema order as
    /// it goes to CRADiPa. It's in the journal event `COMPLIANCE_GEPRUEFT` and in the seal log
    /// (SD-08).
    pub fn hash_hex(&self) -> Result<String, String> {
        let b = serde_json::to_vec(self).map_err(|e| e.to_string())?;
        Ok(hex::encode(Sha256::digest(&b)))
    }

    /// Checks that CRADiPa does when saving; the shop checks beforehand to make a mistake in the
    /// article and not only in the service notice.
    pub fn pruefen(&self) -> Result<(), String> {
        if self.envelope_version != CCE_VERSION {
            return Err(format!(
                "CCE-Version {} nicht unterstützt",
                self.envelope_version
            ));
        }
        if !self.id.starts_with("urn:cradipa:cce:") {
            return Err(format!("CCE-Kennung {} ungültig", self.id));
        }
        if !crate::gtin_gueltig(&self.product_identity.gtin) {
            return Err(format!("GTIN {} ungültig", self.product_identity.gtin));
        }
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Produkt {
    pub gtin: String,
    pub name: String,
    pub mpn: Option<String>,
    pub gs1_digital_link: Option<String>,
    pub granularity: Granularitaet,
    pub eu_dpp_registry_uid: Option<String>,
    pub shop_role: Rolle,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Granularitaet {
    Model,
    Batch,
    Item,
}

/// Role of the shop for the product (Ch. 44: dealer, importer, manufacturer).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Rolle {
    Distributor,
    Importer,
    ManufacturerOwnBrand,
    Fulfillment,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Akteure {
    pub manufacturer: Akteur,
    pub eu_responsible_person: Option<Akteur>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Akteur {
    pub name: String,
    pub country_iso2: String,
    pub postal_address: Option<String>,
    pub electronic_address: Option<String>,
    pub eubw_did: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Cra {
    pub applicable: bool,
    pub category: CraKategorie,
    pub ce_marked: Option<bool>,
    pub eu_doc_ref: Option<Dokument>,
    pub support_period_end: Option<String>,
    pub sbom_commitment: Option<Sbom>,
    pub vex_status: Vex,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum CraKategorie {
    NotApplicable,
    BoundaryReview,
    Default,
    #[serde(rename = "important_class_1")]
    ImportantClass1,
    #[serde(rename = "important_class_2")]
    ImportantClass2,
    Critical,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Dokument {
    pub sha256: Option<String>,
    pub uri: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Sbom {
    pub standard: String,
    pub merkle_root_sha256: String,
    pub disclosure_mode: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Vex {
    pub standard: String,
    pub last_checked: Option<String>,
    pub active_exploited_cves: u32,
    pub advisory_feed_uri: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Dpp {
    pub espr_scope: EsprUmfang,
    pub battery_regulation: Batterie,
    pub eprel_id: Option<String>,
    pub repairability_score_fr: Option<f64>,
    pub spare_parts_years: Option<u32>,
    pub weee_applicable: bool,
    #[serde(default)]
    pub weee_registered_countries: Vec<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum EsprUmfang {
    NotInScope,
    #[serde(rename = "battery_mandatory_2027_02")]
    BatteryMandatory202702,
    ElectronicsIctPlanned,
    ActiveDelegatedAct,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Batterie {
    pub contains_battery: bool,
    pub battery_type: Option<String>,
    pub capacity_wh: Option<f64>,
    pub user_replaceable_art11: Option<bool>,
    pub battery_passport_uri: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Verpackung {
    pub sales_packaging_components: Vec<Komponente>,
    pub dimensions_mm: Option<Masse>,
    pub ppwr_doc_ref: Option<Dokument>,
    #[serde(default)]
    pub sorting_labels: BTreeMap<String, String>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Komponente {
    pub material_code: String,
    pub mass_grams: f64,
    pub recycled_content_pct: Option<f64>,
}

/// External dimensions in millimeters.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Masse {
    pub l: f64,
    pub w: f64,
    pub h: f64,
}

impl Masse {
    /// From the whole millimeters, as the shop runs.
    pub fn aus_mm(l: u32, w: u32, h: u32) -> Self {
        Self {
            l: f64::from(l),
            w: f64::from(w),
            h: f64::from(h),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Gpsr {
    pub warnings: Vec<Text>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Text {
    pub lang: String,
    pub text: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Vertrauen {
    pub trust_tier: Stufe,
    pub attestation_mode: Nachweisart,
    pub verifiable_credential_jwt: Option<String>,
    pub zk_proof_ref: Option<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum Stufe {
    #[serde(rename = "tier_0_unverified_draft")]
    Entwurf,
    #[serde(rename = "tier_1_manufacturer_signed")]
    Hersteller,
    #[serde(rename = "tier_2_importer_signed")]
    Einfuehrer,
    #[serde(rename = "tier_3_community_verified")]
    Gemeinschaft,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Nachweisart {
    None,
    SignedLocalEval,
    SdJwtVc,
    BbsPlusVc,
    #[serde(rename = "zk_sp1_verified")]
    ZkSp1Verified,
    ZkNoirVerified,
}
