//! Prüfung der Hash-Kette (ShopPlan Kap. 06, Ebene 2).

use crate::hash::{Ereignis, HashFehler, NULL_HASH};

/// Ein gespeichertes Ereignis mit seinem gespeicherten Hash.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Gespeichert {
    pub ereignis: Ereignis,
    pub hash: [u8; 32],
}

/// Erste Stelle, an der die Kette nicht stimmt.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Bruch {
    pub seq: u64,
    pub art: BruchArt,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum BruchArt {
    /// `seq` ist nicht Vorgänger + 1 (Lücke, Doppel, Verzweigung).
    SeqLuecke { erwartet: u64 },
    /// `prev_hash` ist nicht der Hash des Vorgängers.
    Vorgaenger,
    /// Gespeicherter Hash passt nicht zum Inhalt.
    Hash { berechnet: [u8; 32] },
    /// Ereignis lässt sich nicht hashen.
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

/// Prüft eine Kette ab `start` (Vorgänger-`seq` und -Hash).
///
/// Für die ganze Kette: `start = (0, NULL_HASH)`.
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

/// Prüft die ganze Kette ab seq 1.
pub fn pruefen_ganz(ereignisse: &[Gespeichert]) -> Result<[u8; 32], Bruch> {
    pruefen(ereignisse, (0, NULL_HASH))
}
