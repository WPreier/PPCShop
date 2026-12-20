// Co-author: OpenAI Codex
//! Check the hash chain (ShopPlan, chap. 06, level 2).

use crate::hash::{Ereignis, HashFehler, NULL_HASH};

/// A saved event with its saved hash.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Gespeichert {
    pub ereignis: Ereignis,
    pub hash: [u8; 32],
}

/// First place where the chain is wrong.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Bruch {
    pub seq: u64,
    pub art: BruchArt,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum BruchArt {
    /// `seq` is not predecessor + 1 (gap, double, branching).
    SeqLuecke { erwartet: u64 },
    /// `prev_hash` is not the hash of the predecessor.
    Vorgaenger,
    /// Saved hash does not match the content.
    Hash { berechnet: [u8; 32] },
    /// Event cannot be hashed.
    Ungueltig(HashFehler),
}

impl std::fmt::Display for Bruch {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match &self.art {
            BruchArt::SeqLuecke { erwartet } => {
                write!(f, "Bruch bei seq {}: erwartet seq {erwartet}", self.seq)
            }
            BruchArt::Vorgaenger => write!(f, "Bruch bei seq {}: prev_hash passt nicht", self.seq),
            BruchArt::Hash { berechnet } => write!(
                f,
                "Bruch bei seq {}: Hash passt nicht zum Inhalt (berechnet {})",
                self.seq,
                hex::encode(berechnet)
            ),
            BruchArt::Ungueltig(e) => write!(f, "Bruch bei seq {}: {e}", self.seq),
        }
    }
}

impl std::error::Error for Bruch {}

/// Checks a chain `start` (Previous`seq` and -hash).
///
/// For the whole chain: `start = (0, NULL_HASH)`.
pub fn pruefen(ereignisse: &[Gespeichert], start: (u64, [u8; 32])) -> Result<[u8; 32], Bruch> {
    let (mut seq, mut vorher) = start;
    for g in ereignisse {
        let e = &g.ereignis;
        if e.seq != seq + 1 {
            return Err(Bruch {
                seq: e.seq,
                art: BruchArt::SeqLuecke { erwartet: seq + 1 },
            });
        }
        if e.prev_hash != vorher {
            return Err(Bruch {
                seq: e.seq,
                art: BruchArt::Vorgaenger,
            });
        }
        let berechnet = e.hash().map_err(|f| Bruch {
            seq: e.seq,
            art: BruchArt::Ungueltig(f),
        })?;
        if berechnet != g.hash {
            return Err(Bruch {
                seq: e.seq,
                art: BruchArt::Hash { berechnet },
            });
        }
        seq = e.seq;
        vorher = g.hash;
    }
    Ok(vorher)
}

/// Check the whole chain from seq 1.
pub fn pruefen_ganz(ereignisse: &[Gespeichert]) -> Result<[u8; 32], Bruch> {
    pruefen(ereignisse, (0, NULL_HASH))
}
