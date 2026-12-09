//! Hash-Vertrag Ereignis-Version 1 (ShopPlan Kap. 40).
//!
//! SHA-256 über genau diese Bytes, in dieser Reihenfolge:
//!
//! ```text
//! "PPC-JOURNAL" 0x00 0x01            Domänentrenner und Vertragsversion
//! u64 big-endian   seq
//! 16 Bytes         event_id (UUID, binär)
//! 32 Bytes         prev_hash (bei seq 1: 32 × 0x00)
//! u16 BE + UTF-8   typ (z. B. "VERKAUF")
//! u16 BE           schema_version des Typs
//! i64 BE           zeitpunkt in Mikrosekunden seit 1970-01-01 UTC
//! u16 BE + UTF-8   geschaefts_ref (Belegnummer oder Vorgangsnummer, leer erlaubt)
//! u32 BE + Bytes   payload_kanon (JSON nach RFC 8785, UTF-8)
//! ```

use sha2::{Digest, Sha256};
use uuid::Uuid;

/// Domänentrenner vor jedem Ereignis-Hash.
pub const DOMAENE: &[u8] = b"PPC-JOURNAL";
/// Version des Hash-Vertrags.
pub const VERTRAG_VERSION: u8 = 1;
/// Vorgänger-Hash des ersten Ereignisses.
pub const NULL_HASH: [u8; 32] = [0u8; 32];

/// Die gehashten Felder eines Journal-Ereignisses.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Ereignis {
    pub seq: u64,
    pub event_id: Uuid,
    pub prev_hash: [u8; 32],
    pub typ: String,
    pub schema_version: u16,
    /// Mikrosekunden seit 1970-01-01 UTC (`recorded_at`).
    pub zeitpunkt_us: i64,
    pub geschaefts_ref: String,
    pub payload_kanon: Vec<u8>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum HashFehler {
    SeqNull,
    TypLeer,
    TypZuLang(usize),
    RefZuLang(usize),
    PayloadZuLang(usize),
}

impl std::fmt::Display for HashFehler {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::SeqNull => write!(f, "seq beginnt bei 1"),
            Self::TypLeer => write!(f, "Ereignistyp fehlt"),
            Self::TypZuLang(n) => write!(f, "Ereignistyp zu lang ({n} Bytes)"),
            Self::RefZuLang(n) => write!(f, "Geschäftsreferenz zu lang ({n} Bytes)"),
            Self::PayloadZuLang(n) => write!(f, "Inhalt zu lang ({n} Bytes)"),
        }
    }
}

impl std::error::Error for HashFehler {}

impl Ereignis {
    /// Die Bytes, über die der Hash gebildet wird.
    pub fn hash_eingabe(&self) -> Result<Vec<u8>, HashFehler> {
        if self.seq == 0 {
            return Err(HashFehler::SeqNull);
        }
        if self.typ.is_empty() {
            return Err(HashFehler::TypLeer);
        }
        let typ = self.typ.as_bytes();
        let referenz = self.geschaefts_ref.as_bytes();
        let typ_laenge = u16::try_from(typ.len()).map_err(|_| HashFehler::TypZuLang(typ.len()))?;
        let ref_laenge =
            u16::try_from(referenz.len()).map_err(|_| HashFehler::RefZuLang(referenz.len()))?;
        let payload_laenge = u32::try_from(self.payload_kanon.len())
            .map_err(|_| HashFehler::PayloadZuLang(self.payload_kanon.len()))?;

        let mut b = Vec::with_capacity(
            DOMAENE.len()
                + 2
                + 8
                + 16
                + 32
                + 2
                + typ.len()
                + 2
                + 8
                + 2
                + referenz.len()
                + 4
                + self.payload_kanon.len(),
        );
        b.extend_from_slice(DOMAENE);
        b.push(0x00);
        b.push(VERTRAG_VERSION);
        b.extend_from_slice(&self.seq.to_be_bytes());
        b.extend_from_slice(self.event_id.as_bytes());
        b.extend_from_slice(&self.prev_hash);
        b.extend_from_slice(&typ_laenge.to_be_bytes());
        b.extend_from_slice(typ);
        b.extend_from_slice(&self.schema_version.to_be_bytes());
        b.extend_from_slice(&self.zeitpunkt_us.to_be_bytes());
        b.extend_from_slice(&ref_laenge.to_be_bytes());
        b.extend_from_slice(referenz);
        b.extend_from_slice(&payload_laenge.to_be_bytes());
        b.extend_from_slice(&self.payload_kanon);
        Ok(b)
    }

    /// SHA-256 nach Hash-Vertrag v1.
    pub fn hash(&self) -> Result<[u8; 32], HashFehler> {
        Ok(Sha256::digest(self.hash_eingabe()?).into())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn beispiel() -> Ereignis {
        Ereignis {
            seq: 1,
            event_id: Uuid::from_u128(0x0193_0000_0000_7000_8000_0000_0000_0001),
            prev_hash: NULL_HASH,
            typ: "KUNDE_ANGELEGT".into(),
            schema_version: 1,
            zeitpunkt_us: 1_798_761_600_000_000,
            geschaefts_ref: String::new(),
            payload_kanon: br#"{"kunde":"K-000001"}"#.to_vec(),
        }
    }

    #[test]
    fn aufbau_der_eingabe() {
        let e = beispiel();
        let b = e.hash_eingabe().unwrap();
        assert_eq!(&b[..11], b"PPC-JOURNAL");
        assert_eq!(&b[11..13], &[0x00, 0x01]);
        assert_eq!(&b[13..21], &1u64.to_be_bytes());
        assert_eq!(&b[21..37], e.event_id.as_bytes());
        assert_eq!(&b[37..69], &[0u8; 32]);
        assert_eq!(&b[69..71], &14u16.to_be_bytes());
        assert_eq!(&b[71..85], b"KUNDE_ANGELEGT");
        assert_eq!(&b[85..87], &1u16.to_be_bytes());
        assert_eq!(&b[87..95], &e.zeitpunkt_us.to_be_bytes());
        assert_eq!(&b[95..97], &0u16.to_be_bytes());
        assert_eq!(&b[97..101], &20u32.to_be_bytes());
        assert_eq!(&b[101..], br#"{"kunde":"K-000001"}"#);
    }

    #[test]
    fn jedes_feld_aendert_den_hash() {
        let basis = beispiel().hash().unwrap();
        let mut e = beispiel();
        e.seq = 2;
        assert_ne!(e.hash().unwrap(), basis);
        let mut e = beispiel();
        e.zeitpunkt_us += 1;
        assert_ne!(e.hash().unwrap(), basis);
        let mut e = beispiel();
        e.geschaefts_ref = "R".into();
        assert_ne!(e.hash().unwrap(), basis);
        let mut e = beispiel();
        e.schema_version = 2;
        assert_ne!(e.hash().unwrap(), basis);
        let mut e = beispiel();
        e.prev_hash[31] = 1;
        assert_ne!(e.hash().unwrap(), basis);
    }

    #[test]
    fn grenzen() {
        let mut e = beispiel();
        e.seq = 0;
        assert_eq!(e.hash(), Err(HashFehler::SeqNull));
        let mut e = beispiel();
        e.geschaefts_ref = "x".repeat(65_536);
        assert_eq!(e.hash(), Err(HashFehler::RefZuLang(65_536)));
        let mut e = beispiel();
        e.typ.clear();
        assert_eq!(e.hash(), Err(HashFehler::TypLeer));
    }
}
