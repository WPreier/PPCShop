//! Siegel in der Datenbank und Belegnummern (Migration 0002).

use postgres::GenericClient;
use ppc_journal::merkle;
use ppc_siegel::{Siegel, Siegelkoerper};

/// Was als Nächstes zu siegeln ist.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct OffenerBereich {
    pub nr: u64,
    pub von_seq: u64,
    pub bis_seq: u64,
    pub letzter_hash: [u8; 32],
    pub merkle_wurzel: [u8; 32],
    pub anzahl_belege: u64,
    pub vorgaenger: [u8; 32],
}

fn fest32(v: &[u8]) -> [u8; 32] {
    v.try_into().unwrap_or([0u8; 32])
}

/// Bereich seit dem letzten Siegel bis zum jüngsten Ereignis; `None`, wenn nichts offen ist.
pub fn offener_bereich<C: GenericClient>(
    c: &mut C,
) -> Result<Option<OffenerBereich>, postgres::Error> {
    let letztes = c.query_opt(
        "SELECT nr, bis_seq, koerper_hash FROM journal.siegel ORDER BY nr DESC LIMIT 1",
        &[],
    )?;
    let (nr, von, vorgaenger) = match letztes {
        Some(r) => {
            let nr: i64 = r.get(0);
            let bis: i64 = r.get(1);
            let h: Vec<u8> = r.get(2);
            (nr + 1, bis + 1, fest32(&h))
        }
        None => (1, 1, [0u8; 32]),
    };
    let Some(ende) = c.query_opt(
        "SELECT seq, hash FROM journal.ereignis ORDER BY seq DESC LIMIT 1",
        &[],
    )?
    else {
        return Ok(None);
    };
    let bis: i64 = ende.get(0);
    if bis < von {
        return Ok(None);
    }
    let letzter: Vec<u8> = ende.get(1);
    let belege: Vec<Vec<u8>> = crate::journal::beleg_hashes(c, von)?
        .into_iter()
        .filter(|(s, _)| *s <= bis)
        .flat_map(|(_, v)| v)
        .collect();
    Ok(Some(OffenerBereich {
        nr: nr as u64,
        von_seq: von as u64,
        bis_seq: bis as u64,
        letzter_hash: fest32(&letzter),
        merkle_wurzel: merkle::wurzel(&belege),
        anzahl_belege: belege.len() as u64,
        vorgaenger,
    }))
}

impl OffenerBereich {
    /// Siegelkörper für diesen Bereich.
    pub fn koerper(&self, erstellt: &str, schluessel: &str) -> Siegelkoerper {
        Siegelkoerper {
            art: "PPC-SIEGEL".into(),
            version: 1,
            nr: self.nr,
            von_seq: self.von_seq,
            bis_seq: self.bis_seq,
            letzter_hash: hex::encode(self.letzter_hash),
            merkle_wurzel: hex::encode(self.merkle_wurzel),
            anzahl_belege: self.anzahl_belege,
            erstellt: erstellt.into(),
            vorgaenger: hex::encode(self.vorgaenger),
            schluessel: schluessel.into(),
        }
    }
}

#[derive(Debug)]
pub enum SiegelDbFehler {
    Datenbank(postgres::Error),
    Format(String),
}

impl std::fmt::Display for SiegelDbFehler {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Datenbank(e) => match e.as_db_error() {
                Some(d) => write!(f, "Datenbank: {}", d.message()),
                None => write!(f, "Datenbank: {e}"),
            },
            Self::Format(e) => write!(f, "Siegel: {e}"),
        }
    }
}

impl std::error::Error for SiegelDbFehler {}

impl From<postgres::Error> for SiegelDbFehler {
    fn from(e: postgres::Error) -> Self {
        Self::Datenbank(e)
    }
}

/// Legt ein signiertes Siegel über `journal.siegel_ablegen()` ab (Rolle `ppc_ledger`).
pub fn ablegen<C: GenericClient>(c: &mut C, s: &Siegel) -> Result<(), SiegelDbFehler> {
    let k = &s.siegel;
    let bytes = k
        .signierbytes()
        .map_err(|e| SiegelDbFehler::Format(e.to_string()))?;
    let kanon = &bytes[ppc_siegel::DOMAENE.len()..];
    let h = |t: &str| hex::decode(t).map_err(|e| SiegelDbFehler::Format(e.to_string()));
    c.execute(
        "SELECT journal.siegel_ablegen($1, $2, $3, $4, $5, $6, $7, $8, $9)",
        &[
            &(k.nr as i64),
            &(k.von_seq as i64),
            &(k.bis_seq as i64),
            &h(&k.letzter_hash)?,
            &kanon,
            &h(&s.ed25519)?,
            &h(&s.ml_dsa_65)?,
            &k.schluessel,
            &h(&k.vorgaenger)?,
        ],
    )?;
    Ok(())
}

/// Alle abgelegten Siegel, nach Nummer.
pub fn alle<C: GenericClient>(c: &mut C) -> Result<Vec<Siegel>, SiegelDbFehler> {
    c.query(
        "SELECT koerper_kanon, ed25519, ml_dsa_65 FROM journal.siegel ORDER BY nr",
        &[],
    )?
    .iter()
    .map(|r| {
        let kanon: Vec<u8> = r.get(0);
        let ed: Vec<u8> = r.get(1);
        let ml: Vec<u8> = r.get(2);
        let siegel: Siegelkoerper =
            serde_json::from_slice(&kanon).map_err(|e| SiegelDbFehler::Format(e.to_string()))?;
        Ok(Siegel {
            siegel,
            ed25519: hex::encode(ed),
            ml_dsa_65: hex::encode(ml),
        })
    })
    .collect()
}

/// Nächste Belegnummer, lückenlos in der Transaktion des Aufrufers (Rolle `ppc_core`).
pub fn naechste_nummer<C: GenericClient>(
    c: &mut C,
    kreis: &str,
    jahr: i32,
) -> Result<String, postgres::Error> {
    Ok(
        c.query_one("SELECT beleg.naechste_nummer($1, $2)", &[&kreis, &jahr])?
            .get(0),
    )
}
