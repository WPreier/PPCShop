// Co-author: OpenAI Codex
//! Key pairs per purpose (ShopPlan chap. 06 "Signierdienst ppc-signer").
//!
//! A pair consists of an Ed25519 and a ML-DSA-65 key and belongs to exactly one purpose. Only the
//! 32-byte seeds are saved. The file is located on the signer VM in an encrypted area that
//! Clevis/Tang unlocks at startup (O-32); it itself is not encrypted.

use serde::{Deserialize, Serialize};

use crate::{ed_paar, ml_dsa_paar, oeffentlich_hex};

/// What a key can sign for. A key has exactly one purpose.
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

/// Secret key couple. `Debug` shows no seeds.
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

/// Public keys; are in the repository, on the seal page and in each BuErf package.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct OeffentlicheSchluessel {
    pub id: String,
    pub zweck: Zweck,
    /// Ed25519, 32 bytes (hex).
    pub ed25519: String,
    /// ML-DSA-65, 1952 bytes (Hex, FIPS 204 encoding).
    pub ml_dsa_65: String,
}

impl Schluesselpaar {
    /// Creates a new pair from the random generator of AWS-LC.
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

    /// Secret key file (only on the signer VM, rights 0600).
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

    /// Signed `bytes` with both keys (ML-DSA-65 randomized, empty context).
    pub fn signieren(&self, bytes: &[u8]) -> Result<(Vec<u8>, Vec<u8>), String> {
        let ed = ed_paar(&self.ed_seed)?.sign(bytes).as_ref().to_vec();
        let ml_paar = ml_dsa_paar(&self.ml_seed)?;
        let mut ml = vec![0u8; crate::ML_DSA_65_SIGNATUR_LAENGE];
        let n = ml_paar.sign(bytes, &mut ml).map_err(|e| e.to_string())?;
        ml.truncate(n);
        Ok((ed, ml))
    }
}
