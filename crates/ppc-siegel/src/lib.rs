//! Siegel des Journals, Format Version 1 (ShopPlan Kap. 06 Ebene 3, Kap. 40).
//!
//! Ein Siegel hält einen lückenlosen Ereignisbereich fest: erste und letzte
//! `seq`, den Hash des letzten Ereignisses, die Merkle-Wurzel über die
//! Beleg-Hashes des Bereichs (RFC 9162) und den Hash des vorigen Siegels.
//! Es enthält nur Hashes, keine Geschäftsdaten, und darf veröffentlicht werden.
//!
//! Signiert wird mit **Ed25519 und ML-DSA-65**; ein Siegel gilt nur, wenn
//! **beide** Signaturen gültig sind (ADR-14). Signierte Bytes:
//!
//! ```text
//! "PPC-SIEGEL" 0x00 0x01 ‖ kanonisches JSON des Siegelkörpers (RFC 8785)
//! ```

use aws_lc_rs::signature::{
    self, Ed25519KeyPair, KeyPair, ML_DSA_65, ML_DSA_65_SIGNING, UnparsedPublicKey,
};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};

pub mod schluessel;

pub use schluessel::{OeffentlicheSchluessel, Schluesselpaar, Zweck};

/// Domänentrenner und Formatversion vor dem Siegelkörper.
pub const DOMAENE: &[u8] = b"PPC-SIEGEL\x00\x01";
/// Länge einer ML-DSA-65-Signatur (FIPS 204).
pub const ML_DSA_65_SIGNATUR_LAENGE: usize = 3309;

/// Der signierte Inhalt eines Siegels.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Siegelkoerper {
    /// Immer "PPC-SIEGEL".
    pub art: String,
    /// Formatversion, hier 1.
    pub version: u8,
    /// Fortlaufende Siegelnummer ab 1.
    pub nr: u64,
    pub von_seq: u64,
    pub bis_seq: u64,
    /// Hash des Ereignisses `bis_seq` (Hex).
    pub letzter_hash: String,
    /// Merkle-Wurzel über alle Beleg-Hashes des Bereichs (Hex, RFC 9162).
    pub merkle_wurzel: String,
    pub anzahl_belege: u64,
    /// Zeitpunkt der Erstellung (RFC 3339, UTC).
    pub erstellt: String,
    /// SHA-256 der signierten Bytes des vorigen Siegels (Hex); bei nr 1 Nullen.
    pub vorgaenger: String,
    /// Kennung des Schlüsselpaars, z. B. "journal-2027-1".
    pub schluessel: String,
}

/// Ein Siegel mit beiden Signaturen, so wie es veröffentlicht wird.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Siegel {
    pub siegel: Siegelkoerper,
    /// Ed25519-Signatur (Hex, 64 Bytes).
    pub ed25519: String,
    /// ML-DSA-65-Signatur (Hex, 3309 Bytes).
    pub ml_dsa_65: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SiegelFehler {
    Format(String),
    Ed25519,
    MlDsa65,
    FalscherSchluessel { erwartet: String, siegel: String },
}

impl std::fmt::Display for SiegelFehler {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Format(e) => write!(f, "Siegelformat: {e}"),
            Self::Ed25519 => write!(f, "Ed25519-Signatur ungültig"),
            Self::MlDsa65 => write!(f, "ML-DSA-65-Signatur ungültig"),
            Self::FalscherSchluessel { erwartet, siegel } => {
                write!(
                    f,
                    "Siegel nennt Schlüssel {siegel}, geprüft wird mit {erwartet}"
                )
            }
        }
    }
}

impl std::error::Error for SiegelFehler {}

impl Siegelkoerper {
    /// Die zu signierenden Bytes.
    pub fn signierbytes(&self) -> Result<Vec<u8>, SiegelFehler> {
        if self.art != "PPC-SIEGEL" || self.version != 1 {
            return Err(SiegelFehler::Format("art/version".into()));
        }
        let wert = serde_json::to_value(self).map_err(|e| SiegelFehler::Format(e.to_string()))?;
        let kanon = ppc_journal::kanon::kanonisch(&wert)
            .map_err(|e| SiegelFehler::Format(e.to_string()))?;
        let mut b = Vec::with_capacity(DOMAENE.len() + kanon.len());
        b.extend_from_slice(DOMAENE);
        b.extend_from_slice(&kanon);
        Ok(b)
    }

    /// SHA-256 der signierten Bytes; steht im nächsten Siegel als `vorgaenger`.
    pub fn hash(&self) -> Result<[u8; 32], SiegelFehler> {
        Ok(Sha256::digest(self.signierbytes()?).into())
    }
}

/// Signiert einen Siegelkörper mit beiden Schlüsseln.
pub fn signieren(koerper: &Siegelkoerper, paar: &Schluesselpaar) -> Result<Siegel, SiegelFehler> {
    if koerper.schluessel != paar.id {
        return Err(SiegelFehler::FalscherSchluessel {
            erwartet: paar.id.clone(),
            siegel: koerper.schluessel.clone(),
        });
    }
    let bytes = koerper.signierbytes()?;
    let (ed, ml) = paar.signieren(&bytes).map_err(SiegelFehler::Format)?;
    Ok(Siegel {
        siegel: koerper.clone(),
        ed25519: hex::encode(ed),
        ml_dsa_65: hex::encode(ml),
    })
}

/// Prüft beide Signaturen gegen die öffentlichen Schlüssel.
pub fn pruefen(s: &Siegel, oeffentlich: &OeffentlicheSchluessel) -> Result<(), SiegelFehler> {
    if s.siegel.schluessel != oeffentlich.id {
        return Err(SiegelFehler::FalscherSchluessel {
            erwartet: oeffentlich.id.clone(),
            siegel: s.siegel.schluessel.clone(),
        });
    }
    let bytes = s.siegel.signierbytes()?;
    let hexd = |t: &str| hex::decode(t).map_err(|e| SiegelFehler::Format(e.to_string()));
    let ed_pub = hexd(&oeffentlich.ed25519)?;
    let ml_pub = hexd(&oeffentlich.ml_dsa_65)?;
    UnparsedPublicKey::new(&signature::ED25519, &ed_pub)
        .verify(&bytes, &hexd(&s.ed25519)?)
        .map_err(|_| SiegelFehler::Ed25519)?;
    UnparsedPublicKey::new(&ML_DSA_65, &ml_pub)
        .verify(&bytes, &hexd(&s.ml_dsa_65)?)
        .map_err(|_| SiegelFehler::MlDsa65)?;
    Ok(())
}

// Nur damit die Signier-Algorithmen an einer Stelle stehen.
pub(crate) fn ml_dsa_paar(seed: &[u8]) -> Result<signature::PqdsaKeyPair, String> {
    signature::PqdsaKeyPair::from_seed(&ML_DSA_65_SIGNING, seed).map_err(|e| e.to_string())
}

pub(crate) fn ed_paar(seed: &[u8]) -> Result<Ed25519KeyPair, String> {
    Ed25519KeyPair::from_seed_unchecked(seed).map_err(|e| e.to_string())
}

pub(crate) fn oeffentlich_hex<K: KeyPair>(k: &K) -> String
where
    K::PublicKey: AsRef<[u8]>,
{
    hex::encode(k.public_key().as_ref())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn koerper(paar: &Schluesselpaar) -> Siegelkoerper {
        Siegelkoerper {
            art: "PPC-SIEGEL".into(),
            version: 1,
            nr: 1,
            von_seq: 1,
            bis_seq: 20,
            letzter_hash: "ab".repeat(32),
            merkle_wurzel: "cd".repeat(32),
            anzahl_belege: 3,
            erstellt: "2027-01-04T23:59:59.000000Z".into(),
            vorgaenger: "00".repeat(32),
            schluessel: paar.id.clone(),
        }
    }

    #[test]
    fn beide_signaturen_gueltig_und_noetig() {
        let paar = Schluesselpaar::erzeugen("journal-test-1", Zweck::Journal).unwrap();
        let oeff = paar.oeffentlich().unwrap();
        let s = signieren(&koerper(&paar), &paar).unwrap();
        assert_eq!(
            hex::decode(&s.ml_dsa_65).unwrap().len(),
            ML_DSA_65_SIGNATUR_LAENGE
        );
        pruefen(&s, &oeff).unwrap();

        let mut falsch = s.clone();
        falsch.siegel.bis_seq = 21;
        assert_eq!(pruefen(&falsch, &oeff), Err(SiegelFehler::Ed25519));

        // Nur ML-DSA kaputt: Ed25519 allein reicht nicht.
        let mut nur_ed = s.clone();
        let mut ml = hex::decode(&nur_ed.ml_dsa_65).unwrap();
        ml[100] ^= 1;
        nur_ed.ml_dsa_65 = hex::encode(ml);
        assert_eq!(pruefen(&nur_ed, &oeff), Err(SiegelFehler::MlDsa65));
    }

    #[test]
    fn schluessel_aus_datei_gleich() {
        let paar = Schluesselpaar::erzeugen("journal-test-2", Zweck::Journal).unwrap();
        let text = paar.als_json_geheim();
        let wieder = Schluesselpaar::aus_json(&text).unwrap();
        assert_eq!(paar.oeffentlich().unwrap(), wieder.oeffentlich().unwrap());
        let s = signieren(&koerper(&wieder), &wieder).unwrap();
        pruefen(&s, &paar.oeffentlich().unwrap()).unwrap();
    }

    #[test]
    fn falscher_schluessel_wird_abgelehnt() {
        let a = Schluesselpaar::erzeugen("journal-a", Zweck::Journal).unwrap();
        let b = Schluesselpaar::erzeugen("journal-b", Zweck::Journal).unwrap();
        let mut k = koerper(&a);
        assert!(signieren(&k, &b).is_err());
        k.schluessel = "journal-b".into();
        let s = signieren(&k, &b).unwrap();
        assert!(pruefen(&s, &a.oeffentlich().unwrap()).is_err());
    }
}
