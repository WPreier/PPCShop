// Co-author: OpenAI Codex
//! Journal events for the evidence from CRADiPa (SD-08 way 1, migration 0006). The SHA-256 of
//! each piece of evidence is in `doc_sha256` and goes into the Merkle tree of the daily seal, which
//! is confirmed by PPC-Seals and the repository `ppcshop-seal`. Without any change to CRADiPa it
//! can therefore be proven which envelope, which traffic light and which draft report existed
//! at what time.
//!
//! The payload is canonical JSON without floating point (Ch. 40): Masses in grams and empty space
//! in promille are as strings.
//!
//! Die `event_id` is derived from type and content (UUID v5): The same proof booked a second time
//! does not result in a second event.

use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use uuid::Uuid;

use crate::antworten::{Ampel, Entscheidung, Meldestufe, PpwrBewertung};

/// Frozen UUID namespace. Domain changes must preserve event idempotency.
fn namensraum() -> Uuid {
    Uuid::from_u128(0x983eebcac1e750d78de60d605242cacd)
}

/// a final booking request without database reference; `ppc_db::journal::Antrag` is formed from
/// this with business date and actor.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Buchung {
    pub event_id: Uuid,
    pub typ: &'static str,
    pub schema_version: i16,
    pub geschaefts_ref: String,
    pub payload_kanon: Vec<u8>,
    /// Hashes of the evidence (32 bytes each).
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

/// Name of the traffic light in journal and catalog.
pub fn ampel_text(a: Ampel) -> &'static str {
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

/// Percentage of CRADiPa → whole promille as text, without floating point calculation (decimal
/// representation with a decimal point, point removed).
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

/// `COMPLIANCE_GEPRUEFT` (SD-04): per article and country after the standard check.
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

/// Which article a decision is stored for in the shop, and how long it counts there.
#[derive(Debug, Clone, Copy)]
pub struct Artikelbezug<'a> {
    pub artikelnummer: &'a str,
    pub revision: i32,
    pub geprueft: jiff::Timestamp,
    pub gueltig_bis: jiff::Timestamp,
}

/// `COMPLIANCE_GEPRUEFT` for the evidence of one article (migration 0025). Same content as
/// [`compliance_geprueft`], in addition article, revision, time of the check and validity. Every
/// check is an event of its own, also with the same result.
pub fn artikel_geprueft(
    g: &str,
    cce_hash: &str,
    land: &str,
    e: &Entscheidung,
    a: &Artikelbezug<'_>,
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
            "artikelnummer": a.artikelnummer,
            "revision": a.revision,
            "geprueft": a.geprueft.to_string(),
            "gueltig_bis": a.gueltig_bis.to_string(),
        }),
        &[cce_hash],
    )
}

/// `VERPACKUNG_BEWERTET` (SD-05): carton selection at the packing place; `begruendung` only if the
/// packer deviates from the result (Admin Level 1).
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

/// `EPR_GEBUCHT` (SD-05): Mass per shipment, country and material as reported to CRADiPa.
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

/// `EPR_MONATSBELEG` (SD-05): the sealed monthly receipt (PDF/A) and the sum of CRADiPa from which
/// it was created (hash of the answer as received).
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

/// `MELDUNG_ENTWURF` (SD-06): Draft of CRADiPa, Hash about the response as received.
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

/// `MELDUNG_ABGESCHICKT` (SD-06): sent by Wolfgang (Level 3), with the hash of the actual content
/// sent and the receipt confirmation, if available.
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

/// Type of other evidence.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Nachweis {
    /// SBOM-Commitment (Merkle-root) from the envelope
    Sbom,
    /// Digest of an SD JWT test for corporate clients
    SdJwt,
    /// Cover of a CC evidence
    Zk,
}

/// `NACHWEIS_ERFASST` (SD-08): SBOM commitment, SD-JWT or ZK proof.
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
        // same proof → same event_id; other country → other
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
