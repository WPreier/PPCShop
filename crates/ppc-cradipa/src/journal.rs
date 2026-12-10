//! Journal-Ereignisse für die Nachweise aus CRADiPa (SD-08 Weg 1, Migration
//! 0006). Jeder Nachweis steht mit seinem SHA-256 in `doc_sha256` und geht
//! damit in den Merkle-Baum des Tagessiegels, das PPC-Seals bestätigt und
//! das Repository `ppcshop-siegel` veröffentlicht. So ist ohne Änderung an
//! CRADiPa belegbar, welcher Umschlag, welche Ampel und welcher
//! Meldungsentwurf wann vorlagen.
//!
//! Die Nutzlast ist kanonisches JSON ohne Gleitkomma (Kap. 40): Massen in
//! Gramm und Leerraum in Promille stehen als Zeichenkette.
//!
//! Die `event_id` ist aus Typ und Inhalt abgeleitet (UUID v5): Derselbe
//! Nachweis ein zweites Mal gebucht ergibt kein zweites Ereignis.

use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use uuid::Uuid;

use crate::antworten::{Ampel, Entscheidung, Meldestufe, PpwrBewertung};

/// Namensraum der abgeleiteten Ereignis-UUIDs (UUID v5 von `ppcshop.online/cradipa`).
fn namensraum() -> Uuid {
    Uuid::new_v5(&Uuid::NAMESPACE_URL, b"https://ppcshop.online/cradipa")
}

/// Ein fertiger Buchungsantrag ohne Datenbankbezug; `ppc_db::journal::Antrag`
/// wird daraus mit Geschäftsdatum und Akteur gebildet.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Buchung {
    pub event_id: Uuid,
    pub typ: &'static str,
    pub schema_version: i16,
    pub geschaefts_ref: String,
    pub payload_kanon: Vec<u8>,
    /// Hashes der Nachweise (je 32 Bytes).
    pub doc_sha256: Vec<Vec<u8>>,
}

fn hash32(hex_text: &str) -> Result<Vec<u8>, String> {
    match hex::decode(hex_text) {
        Ok(b) if b.len() == 32 => Ok(b),
        _ => Err(format!("kein SHA-256 (64 Hex-Zeichen): {hex_text:?}")),
    }
}

fn buchung(
    typ: &'static str,
    referenz: String,
    inhalt: Value,
    docs: &[&str],
) -> Result<Buchung, String> {
    let payload_kanon = ppc_journal::kanon::kanonisch(&inhalt).map_err(|e| e.to_string())?;
    let mut id_quelle = Vec::with_capacity(payload_kanon.len() + 64);
    id_quelle.extend_from_slice(typ.as_bytes());
    id_quelle.push(0);
    id_quelle.extend_from_slice(referenz.as_bytes());
    id_quelle.push(0);
    id_quelle.extend_from_slice(&payload_kanon);
    Ok(Buchung {
        event_id: Uuid::new_v5(&namensraum(), &id_quelle),
        typ,
        schema_version: 1,
        geschaefts_ref: referenz,
        payload_kanon,
        doc_sha256: docs.iter().map(|d| hash32(d)).collect::<Result<_, _>>()?,
    })
}

fn gtin(g: &str) -> Result<&str, String> {
    if crate::gtin_gueltig(g) {
        Ok(g)
    } else {
        Err(format!("GTIN {g} ungültig"))
    }
}

fn ampel_text(a: Ampel) -> &'static str {
    match a {
        Ampel::Green => "gruen",
        Ampel::Yellow => "gelb",
        Ampel::Red => "rot",
    }
}

/// SHA-256 (hex) beliebiger Bytes, z. B. eines Meldungsentwurfs wie empfangen.
pub fn sha256_hex(b: &[u8]) -> String {
    hex::encode(Sha256::digest(b))
}

/// Prozentwert von CRADiPa → ganze Promille als Text, ohne Gleitkomma-Rechnung
/// (Dezimaldarstellung mit einer Nachkommastelle, Punkt entfernt).
pub fn promille(prozent: f64) -> Result<String, String> {
    let t = format!("{prozent:.1}");
    let (ganz, teil) = t
        .split_once('.')
        .ok_or("Prozentwert ohne Nachkommastelle")?;
    if ganz.starts_with('-') || !ganz.bytes().all(|b| b.is_ascii_digit()) {
        return Err(format!("Prozentwert {t} ungültig"));
    }
    let n: u32 = format!("{ganz}{teil}")
        .parse()
        .map_err(|_| format!("Prozentwert {t} ungültig"))?;
    if n > 1000 {
        return Err(format!("Prozentwert {t} über 100"));
    }
    Ok(n.to_string())
}

/// `COMPLIANCE_GEPRUEFT` (SD-04): je Artikel und Land nach der Regelprüfung.
pub fn compliance_geprueft(
    g: &str,
    cce_hash: &str,
    land: &str,
    e: &Entscheidung,
) -> Result<Buchung, String> {
    let regeln: Vec<&str> = e.findings.iter().map(|f| f.rule_id.as_str()).collect();
    buchung(
        "COMPLIANCE_GEPRUEFT",
        format!("ARTIKEL:{}", gtin(g)?),
        json!({
            "gtin": g,
            "cce_hash": cce_hash,
            "land": land,
            "ampel": ampel_text(e.overall),
            "regelstand": e.policy_pack_version,
            "engine": e.engine_id,
            "regeln": regeln,
        }),
        &[cce_hash],
    )
}

/// `VERPACKUNG_BEWERTET` (SD-05): Kartonwahl am Packplatz; `begruendung`
/// nur, wenn der Packer vom Ergebnis abweicht (Admin-Stufe 1).
pub fn verpackung_bewertet(
    sendung: &str,
    b: &PpwrBewertung,
    begruendung: Option<&str>,
) -> Result<Buchung, String> {
    buchung(
        "VERPACKUNG_BEWERTET",
        format!("SENDUNG:{sendung}"),
        json!({
            "sendung": sendung,
            "karton": b.carton_id,
            "leerraum_promille": promille(b.empty_space_pct)?,
            "art24_eingehalten": b.compliant_art24,
            "abweichung_begruendung": begruendung,
        }),
        &[],
    )
}

/// `EPR_GEBUCHT` (SD-05): Masse je Sendung, Land und Material, wie an CRADiPa gemeldet.
pub fn epr_gebucht(
    sendung: &str,
    land: &str,
    material: &str,
    gramm: u32,
) -> Result<Buchung, String> {
    buchung(
        "EPR_GEBUCHT",
        format!("SENDUNG:{sendung}"),
        json!({
            "sendung": sendung,
            "land": land,
            "material": material,
            "gramm": gramm.to_string(),
        }),
        &[],
    )
}

/// `EPR_MONATSBELEG` (SD-05): der gesiegelte Monatsbeleg (PDF/A) und die
/// Summe von CRADiPa, aus der er entstand (Hash der Antwort wie empfangen).
pub fn epr_monatsbeleg(
    periode: &str,
    beleg_sha256: &str,
    summe_sha256: &str,
) -> Result<Buchung, String> {
    buchung(
        "EPR_MONATSBELEG",
        format!("EPR:{periode}"),
        json!({
            "periode": periode,
            "beleg_sha256": beleg_sha256,
            "summe_sha256": summe_sha256,
        }),
        &[beleg_sha256, summe_sha256],
    )
}

fn stufe_text(s: Meldestufe) -> &'static str {
    match s {
        Meldestufe::Fruehwarnung24h => "fruehwarnung_24h",
        Meldestufe::Meldung72h => "meldung_72h",
        Meldestufe::Abschluss14d => "abschluss_14d",
    }
}

/// `MELDUNG_ENTWURF` (SD-06): Entwurf von CRADiPa, Hash über die Antwort wie empfangen.
pub fn meldung_entwurf(
    g: &str,
    kennung: &str,
    stufe: Meldestufe,
    entwurf_sha256: &str,
) -> Result<Buchung, String> {
    buchung(
        "MELDUNG_ENTWURF",
        format!("MELDUNG:{kennung}"),
        json!({
            "gtin": gtin(g)?,
            "kennung": kennung,
            "stufe": stufe_text(stufe),
            "entwurf_sha256": entwurf_sha256,
        }),
        &[entwurf_sha256],
    )
}

/// `MELDUNG_ABGESCHICKT` (SD-06): von Wolfgang abgeschickt (Stufe 3), mit dem
/// Hash des tatsächlich gesendeten Inhalts und der Eingangsbestätigung, falls vorhanden.
pub fn meldung_abgeschickt(
    g: &str,
    kennung: &str,
    stufe: Meldestufe,
    gesendet_sha256: &str,
    bestaetigung: Option<&str>,
) -> Result<Buchung, String> {
    buchung(
        "MELDUNG_ABGESCHICKT",
        format!("MELDUNG:{kennung}"),
        json!({
            "gtin": gtin(g)?,
            "kennung": kennung,
            "stufe": stufe_text(stufe),
            "gesendet_sha256": gesendet_sha256,
            "eingangsbestaetigung": bestaetigung,
        }),
        &[gesendet_sha256],
    )
}

/// Art eines sonstigen Nachweises.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Nachweis {
    /// SBOM-Commitment (Merkle-Wurzel) aus dem Umschlag
    Sbom,
    /// Digest eines SD-JWT-Nachweises für Firmenkunden
    SdJwt,
    /// Umschlag eines ZK-Beweises
    Zk,
}

/// `NACHWEIS_ERFASST` (SD-08): SBOM-Commitment, SD-JWT oder ZK-Beweis.
pub fn nachweis_erfasst(g: &str, art: Nachweis, sha256: &str) -> Result<Buchung, String> {
    let art = match art {
        Nachweis::Sbom => "sbom",
        Nachweis::SdJwt => "sd_jwt",
        Nachweis::Zk => "zk",
    };
    buchung(
        "NACHWEIS_ERFASST",
        format!("ARTIKEL:{}", gtin(g)?),
        json!({ "gtin": g, "art": art, "sha256": sha256 }),
        &[sha256],
    )
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used)]
    use super::*;
    use crate::antworten::Befund;

    fn entscheidung() -> Entscheidung {
        Entscheidung {
            engine_id: "regorus-0.15".into(),
            policy_pack_version: "eu-core-2026.12".into(),
            overall: Ampel::Red,
            findings: vec![Befund {
                rule_id: "GPSR-001".into(),
                regulation: "GPSR".into(),
                severity: Ampel::Red,
                message: "EU-Verantwortlicher fehlt".into(),
            }],
        }
    }

    #[test]
    fn compliance_ereignis_ist_kanonisch_und_wiederholbar() {
        let h = "ab".repeat(32);
        let a = compliance_geprueft("4043619838691", &h, "AT", &entscheidung()).unwrap();
        assert!(ppc_journal::kanon::ist_kanonisch(&a.payload_kanon));
        let text = String::from_utf8(a.payload_kanon.clone()).unwrap();
        assert!(text.contains(r#""ampel":"rot""#), "{text}");
        assert!(text.contains(r#""regeln":["GPSR-001"]"#), "{text}");
        assert_eq!(a.doc_sha256, vec![vec![0xab; 32]]);
        assert_eq!(a.geschaefts_ref, "ARTIKEL:4043619838691");
        // gleicher Nachweis → gleiche event_id; anderes Land → andere
        let b = compliance_geprueft("4043619838691", &h, "AT", &entscheidung()).unwrap();
        assert_eq!(a.event_id, b.event_id);
        let c = compliance_geprueft("4043619838691", &h, "DE", &entscheidung()).unwrap();
        assert_ne!(a.event_id, c.event_id);
        assert!(compliance_geprueft("4043619838691", "kurz", "AT", &entscheidung()).is_err());
        assert!(compliance_geprueft("123", &h, "AT", &entscheidung()).is_err());
    }

    #[test]
    fn verpackung_epr_meldung_nachweis() {
        let b = PpwrBewertung {
            carton_id: "PPC-K1".into(),
            empty_space_pct: 91.75,
            compliant_art24: false,
        };
        let v = verpackung_bewertet("S-1", &b, Some("nur dieser Karton da")).unwrap();
        let t = String::from_utf8(v.payload_kanon).unwrap();
        assert!(
            t.contains(r#""leerraum_promille":"918""#)
                || t.contains(r#""leerraum_promille":"917""#),
            "{t}"
        );
        let e = epr_gebucht("S-1", "AT", "PAP 20", 120).unwrap();
        assert!(
            String::from_utf8(e.payload_kanon)
                .unwrap()
                .contains(r#""gramm":"120""#)
        );
        let h = sha256_hex(b"beleg");
        assert_eq!(
            epr_monatsbeleg("2027-01", &h, &h).unwrap().doc_sha256.len(),
            2
        );
        let m = meldung_entwurf(
            "4023125030574",
            "CVE-2026-00001",
            Meldestufe::Fruehwarnung24h,
            &h,
        )
        .unwrap();
        let s = meldung_abgeschickt(
            "4023125030574",
            "CVE-2026-00001",
            Meldestufe::Fruehwarnung24h,
            &h,
            None,
        )
        .unwrap();
        assert_eq!(m.geschaefts_ref, s.geschaefts_ref);
        assert_ne!(m.event_id, s.event_id);
        let n = nachweis_erfasst("4023125030574", Nachweis::Sbom, &h).unwrap();
        assert_eq!(n.typ, "NACHWEIS_ERFASST");
        assert_eq!(promille(0.0).unwrap(), "0");
        assert_eq!(promille(100.0).unwrap(), "1000");
        assert_eq!(promille(40.04).unwrap(), "400");
        assert!(promille(100.1).is_err());
        assert!(promille(-1.0).is_err());
        assert!(promille(f64::NAN).is_err());
    }
}
