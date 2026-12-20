// Co-author: OpenAI Codex
//! Test vectors of the Hash Treaty (`journal/vektoren-v1.json`The following are the main features
//! of the "shop plan" in Chapter 40.
//!
//! ppc-core, ppc-ledger, ppc-verify, the database function `journal.buchen()` and the customer test
//! program shall be all vectors.

use serde::{Deserialize, Serialize};
use serde_json::Value;
use uuid::Uuid;

use crate::hash::Ereignis;
use crate::kanon;
use crate::kette::{self, Gespeichert};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Vektordatei {
    pub beschreibung: String,
    pub vertrag: u8,
    pub ereignisse: Vec<Vektor>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Vektor {
    pub seq: u64,
    pub event_id: Uuid,
    pub prev_hash: String,
    pub typ: String,
    pub schema_version: u16,
    /// RFC 3339 in UTC with six decimal places.
    pub zeitpunkt: String,
    pub zeitpunkt_us: i64,
    pub geschaefts_ref: String,
    /// Content in any key order as a service could deliver it.
    pub payload: Value,
    /// Canonic bytes of content as text (UTF-8).
    pub payload_kanon: String,
    /// The complete hash input in Hex (for troubleshooting in other languages).
    pub hash_eingabe_hex: String,
    pub hash: String,
}

impl Vektor {
    pub fn ereignis(&self) -> Result<Ereignis, String> {
        Ok(Ereignis {
            seq: self.seq,
            event_id: self.event_id,
            prev_hash: hex32(&self.prev_hash)?,
            typ: self.typ.clone(),
            schema_version: self.schema_version,
            zeitpunkt_us: self.zeitpunkt_us,
            geschaefts_ref: self.geschaefts_ref.clone(),
            payload_kanon: self.payload_kanon.as_bytes().to_vec(),
        })
    }
}

pub fn hex32(s: &str) -> Result<[u8; 32], String> {
    let v = hex::decode(s).map_err(|e| format!("Hex: {e}"))?;
    v.try_into()
        .map_err(|_| "Hash muss 32 Bytes haben".to_string())
}

/// RFC 3339 with microseconds from microseconds since 1970.
pub fn zeit_text(us: i64) -> Option<String> {
    let t = jiff::Timestamp::from_microsecond(us).ok()?;
    let mikro = us.rem_euclid(1_000_000);
    Some(format!("{}.{mikro:06}Z", t.strftime("%Y-%m-%dT%H:%M:%S")))
}

/// Checks all vectors: time, canonization, hash input, hash and chain.
pub fn pruefen(datei: &Vektordatei) -> Result<(), String> {
    if datei.vertrag != crate::VERTRAG_VERSION {
        return Err(format!("Vertrag {} unbekannt", datei.vertrag));
    }
    let mut kette_daten = Vec::new();
    for v in &datei.ereignisse {
        let s = v.seq;
        if zeit_text(v.zeitpunkt_us).as_deref() != Some(v.zeitpunkt.as_str()) {
            return Err(format!("seq {s}: zeitpunkt passt nicht zu zeitpunkt_us"));
        }
        let k = kanon::kanonisch(&v.payload).map_err(|e| format!("seq {s}: {e}"))?;
        if k != v.payload_kanon.as_bytes() {
            return Err(format!("seq {s}: Kanonisierung weicht ab"));
        }
        let e = v.ereignis().map_err(|f| format!("seq {s}: {f}"))?;
        let eingabe = e.hash_eingabe().map_err(|f| format!("seq {s}: {f}"))?;
        if hex::encode(&eingabe) != v.hash_eingabe_hex {
            return Err(format!("seq {s}: Hash-Eingabe weicht ab"));
        }
        let hash = hex32(&v.hash).map_err(|f| format!("seq {s}: {f}"))?;
        kette_daten.push(Gespeichert { ereignis: e, hash });
    }
    kette::pruefen_ganz(&kette_daten).map_err(|b| b.to_string())?;
    Ok(())
}
