//! `ppc-cradipa`: Anbindung von CRADiPa an PPCShop (ShopPlan Kap. 50).
//!
//! CRADiPa läuft als eigener Dienst (`cradipa-edge`) in der Netzzone Kern und
//! ist von außen nicht erreichbar. PPCShop baut nichts nach, was CRADiPa kann:
//! Regelprüfung, Produktpass, PPWR-Leerraum, EPR-Summen, Monitoring und
//! ENISA-Entwurf kommen von dort. Dieses Crate enthält
//!
//! * [`cce`]: den Datenumschlag CCE v0.1 (CRADiPa Compliance Envelope) mit
//!   Prüfsumme für das Journal,
//! * [`abbildung`]: Shop-Artikel → CCE (SD-04),
//! * [`client`]: Aufrufe an `cradipa-edge` mit HMAC v1 (SD-04 bis SD-07),
//! * [`antworten`]: Antworttypen (Ampel, Pass, PPWR, EPR, Meldungsentwurf),
//! * [`zwischenspeicher`]: Rückfall auf den zuletzt gültigen Pass,
//! * [`journal`]: Journal-Ereignisse für jeden Nachweis (SD-08 Weg 1),
//! * [`katalog`]: die Gegenrichtung `GET /api/v1/compliance/katalog`
//!   (Prüfung der Anmeldung von CRADiPa und Antwort mit `etag`).
//!
//! Vertrag: `docs/schnittstellen/cradipa.md`.

pub mod abbildung;
pub mod antworten;
pub mod cce;
pub mod client;
pub mod journal;
pub mod katalog;
pub mod zwischenspeicher;

/// Protokollkennung der Signierzeile für alle Aufrufe zwischen PPCShop und
/// CRADiPa (Aufbau wie SD-01, andere erste Zeile).
pub const PROTOKOLL: &str = "PPC-CRADIPA-v1";

/// Kleinste Version von `cradipa-edge`, mit der dieses Crate getestet ist.
pub const CRADIPA_MIN_VERSION: (u64, u64, u64) = (0, 9, 0);

/// Prüft eine GTIN (8, 12, 13 oder 14 Ziffern, Prüfziffer nach GS1).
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
