//! Schlüsselpaare je Zweck (ShopPlan Kap. 06 "Signierdienst ppc-signer").
//!
//! Ein Paar besteht aus einem Ed25519- und einem ML-DSA-65-Schlüssel und
//! gehört zu genau einem Zweck. Gespeichert werden nur die 32-Byte-Seeds.
//! Die Datei liegt auf der Signier-VM in einem verschlüsselten Bereich, den
//! Clevis/Tang beim Start entsperrt (O-32); sie selbst ist nicht verschlüsselt.

use serde::{Deserialize, Serialize};

use crate::{ed_paar, ml_dsa_paar, oeffentlich_hex};

/// Wofür ein Schlüssel signieren darf. Ein Schlüssel hat genau einen Zweck.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Zweck {
    Journal,
    Seitenmanifest,
    Buerf,
    Release,
}

#[derive(Serialize, Deserialize)]
struct Datei {
    id: String,
    zweck: Zweck,
    ed25519_seed: String,
    ml_dsa_65_seed: String,
}

/// Geheimes Schlüsselpaar. `Debug` zeigt keine Seeds.
pub struct Schluesselpaar {
    pub id: String,
    pub zweck: Zweck,
    ed_seed: [u8; 32],
    ml_seed: [u8; 32],
}

impl std::fmt::Debug for Schluesselpaar {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Schluesselpaar")
            .field("id", &self.id)
            .field("zweck", &self.zweck)
            .finish_non_exhaustive()
    }
}

impl Drop for Schluesselpaar {
    fn drop(&mut self) {
        self.ed_seed.fill(0);
        self.ml_seed.fill(0);
    }
}

/// Öffentliche Schlüssel; liegen im Repository, auf der Siegel-Seite und in jedem BuErf-Paket.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct OeffentlicheSchluessel {
    pub id: String,
    pub zweck: Zweck,
    /// Ed25519, 32 Bytes (Hex).
    pub ed25519: String,
    /// ML-DSA-65, 1952 Bytes (Hex, FIPS 204 Kodierung).
    pub ml_dsa_65: String,
}

impl Schluesselpaar {
    /// Erzeugt ein neues Paar aus dem Zufallsgenerator von AWS-LC.
    pub fn erzeugen(id: &str, zweck: Zweck) -> Result<Self, String> {
        if id.is_empty() || !id.chars().all(|c| c.is_ascii_alphanumeric() || c == '-') {
            return Err("Schlüssel-ID: nur Buchstaben, Ziffern und Bindestrich".into());
        }
        let mut ed_seed = [0u8; 32];
        let mut ml_seed = [0u8; 32];
        aws_lc_rs::rand::fill(&mut ed_seed).map_err(|e| e.to_string())?;
        aws_lc_rs::rand::fill(&mut ml_seed).map_err(|e| e.to_string())?;
        let p = Self {
            id: id.into(),
            zweck,
            ed_seed,
            ml_seed,
        };
        p.oeffentlich()?;
        Ok(p)
    }

    pub fn aus_json(text: &str) -> Result<Self, String> {
        let d: Datei = serde_json::from_str(text).map_err(|e| e.to_string())?;
        let seed = |s: &str| -> Result<[u8; 32], String> {
            hex::decode(s)
                .map_err(|e| e.to_string())?
                .try_into()
                .map_err(|_| "Seed muss 32 Bytes haben".to_string())
        };
        let p = Self {
            id: d.id,
            zweck: d.zweck,
            ed_seed: seed(&d.ed25519_seed)?,
            ml_seed: seed(&d.ml_dsa_65_seed)?,
        };
        p.oeffentlich()?;
        Ok(p)
    }

    /// Geheime Schlüsseldatei (nur auf der Signier-VM, Rechte 0600).
    pub fn als_json_geheim(&self) -> String {
        let d = Datei {
            id: self.id.clone(),
            zweck: self.zweck,
            ed25519_seed: hex::encode(self.ed_seed),
            ml_dsa_65_seed: hex::encode(self.ml_seed),
        };
        serde_json::to_string_pretty(&d).unwrap_or_default()
    }

    pub fn oeffentlich(&self) -> Result<OeffentlicheSchluessel, String> {
        Ok(OeffentlicheSchluessel {
            id: self.id.clone(),
            zweck: self.zweck,
            ed25519: oeffentlich_hex(&ed_paar(&self.ed_seed)?),
            ml_dsa_65: oeffentlich_hex(&ml_dsa_paar(&self.ml_seed)?),
        })
    }

    /// Signiert `bytes` mit beiden Schlüsseln (ML-DSA-65 randomisiert, leerer Kontext).
    pub fn signieren(&self, bytes: &[u8]) -> Result<(Vec<u8>, Vec<u8>), String> {
        let ed = ed_paar(&self.ed_seed)?.sign(bytes).as_ref().to_vec();
        let ml_paar = ml_dsa_paar(&self.ml_seed)?;
        let mut ml = vec![0u8; crate::ML_DSA_65_SIGNATUR_LAENGE];
        let n = ml_paar.sign(bytes, &mut ml).map_err(|e| e.to_string())?;
        ml.truncate(n);
        Ok((ed, ml))
    }
}
