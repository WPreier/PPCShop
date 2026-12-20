// Co-author: OpenAI Codex
//! `ppc-cradipa`: Connection of CRADiPa to PPCShop (ShopPlan, chap. 50).
//!
//! CRADiPa is operating as its own service (`cradipa-edge`) in the core network zone and is not
//! accessible from the outside. PPCShop does not replicate anything that CRADiPa can do: Control
//! check, product pass, PPWR empty space, EPR sum, monitoring and ENISA draft come from there. This
//! Crate contains:
//!
//! * [`cce`]: the data envelope CCE v0.1 (CRADiPa Compliance Envelope) with
//!   checksum for the journal,
//! * [`abbildung`]: Shop item → CCE (SD-04),
//! * [`client`]: Calls to `cradipa-edge` with HMAC v1 (SD-04 to SD-07),
//! * [`antworten`]: Types of response (light, pass, PPWR, EPR, draft message),
//! * [`zwischenspeicher`]: relapse to the last valid passport,
//! * [`journal`]: Journal events for each proof (SD-08 way 1),
//! * [`katalog`]: the opposite direction `GET /api/v1/compliance/katalog`
//!   (Examination of the registration of CRADiPa and reply with `etag`).
//!
//! Contract: `docs/schnittstellen/cradipa.md`.

pub mod abbildung;
pub mod antworten;
pub mod cce;
pub mod client;
pub mod journal;
pub mod katalog;
pub mod zwischenspeicher;

/// Log identifier of the signing line for all calls between PPCShop and CRADiPa (structure like
/// SD-01, other first line).
pub const PROTOKOLL: &str = "PPC-CRADIPA-v1";

/// Smallest version of `cradipa-edge`with which this Crate is tested.
pub const CRADIPA_MIN_VERSION: (u64, u64, u64) = (0, 9, 0);

/// Checks a GTIN (8, 12, 13 or 14 digits, GS1 check digit).
pub fn gtin_gueltig(gtin: &str) -> bool {
    let b = gtin.as_bytes();
    if !matches!(b.len(), 8 | 12 | 13 | 14) || !b.iter().all(u8::is_ascii_digit) {
        return false;
    }
    let (rumpf, pruef) = b.split_at(b.len() - 1);
    let summe: u32 = rumpf
        .iter()
        .rev()
        .enumerate()
        .map(|(i, z)| u32::from(z - b'0') * if i % 2 == 0 { 3 } else { 1 })
        .sum();
    (10 - summe % 10) % 10 == u32::from(pruef[0] - b'0')
}

/// GTIN auf 14 Stellen (GS1 Digital Link `/01/{gtin14}`).
pub fn gtin14(gtin: &str) -> Option<String> {
    gtin_gueltig(gtin).then(|| format!("{gtin:0>14}"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn gtin_pruefziffer() {
        assert!(gtin_gueltig("4043619838691"));
        assert!(gtin_gueltig("5099206103726"));
        assert!(!gtin_gueltig("4043619838692"));
        assert!(!gtin_gueltig("40436198386a1"));
        assert!(!gtin_gueltig("123"));
        assert_eq!(gtin14("4043619838691").as_deref(), Some("04043619838691"));
        assert_eq!(gtin14("4043619838690"), None);
    }
}
