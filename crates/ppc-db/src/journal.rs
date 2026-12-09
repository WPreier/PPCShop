//! Journal-Zugriff für ppc-core (Buchen) und Prüfprogramme (Lesen).

use jiff::Timestamp;
use jiff::civil::Date;
use postgres::GenericClient;
use ppc_journal::Ereignis;
use ppc_journal::kette::Gespeichert;
use uuid::Uuid;

/// Ein Buchungsantrag an `journal.buchen()`.
#[derive(Debug, Clone)]
pub struct Antrag {
    /// Antrags-UUID; dieselbe UUID ein zweites Mal erzeugt kein zweites Ereignis.
    pub event_id: Uuid,
    pub typ: String,
    pub schema_version: i16,
    pub business_date: Date,
    pub actor: String,
    /// Kanonische Bytes (`ppc_journal::kanon::kanonisch`).
    pub payload_kanon: Vec<u8>,
    pub geschaefts_ref: String,
    pub vorgang_id: Option<Uuid>,
    pub refs_event_id: Option<Uuid>,
    /// SHA-256 der zugehörigen Belege (je 32 Bytes); gehen in den Merkle-Baum des Siegels.
    pub doc_sha256: Vec<Vec<u8>>,
}

/// Antwort von `journal.buchen()`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Gebucht {
    pub seq: i64,
    pub hash: Vec<u8>,
    /// `false`, wenn der Antrag schon gebucht war (Wiederholung).
    pub neu: bool,
}

/// Bucht in der laufenden Transaktion des Aufrufers.
pub fn buchen<C: GenericClient>(c: &mut C, a: &Antrag) -> Result<Gebucht, postgres::Error> {
    let r = c.query_one(
        "SELECT ergebnis_seq, ergebnis_hash, neu FROM journal.buchen(
            p_event_id => $1, p_typ => $2, p_schema_version => $3, p_business_date => $4,
            p_actor => $5, p_payload_kanon => $6, p_geschaefts_ref => $7,
            p_vorgang_id => $8, p_refs_event_id => $9, p_doc_sha256 => $10)",
        &[
            &a.event_id,
            &a.typ,
            &a.schema_version,
            &a.business_date,
            &a.actor,
            &a.payload_kanon,
            &a.geschaefts_ref,
            &a.vorgang_id,
            &a.refs_event_id,
            &(!a.doc_sha256.is_empty()).then_some(&a.doc_sha256),
        ],
    )?;
    Ok(Gebucht {
        seq: r.get(0),
        hash: r.get(1),
        neu: r.get(2),
    })
}

/// Liest Ereignisse ab `ab_seq` (einschließlich) in Reihenfolge.
pub fn lesen<C: GenericClient>(
    c: &mut C,
    ab_seq: i64,
) -> Result<Vec<Gespeichert>, postgres::Error> {
    let zeilen = c.query(
        "SELECT seq, event_id, prev_hash, event_type, schema_version, recorded_at,
                geschaefts_ref, payload_kanon, hash
           FROM journal.ereignis WHERE seq >= $1 ORDER BY seq",
        &[&ab_seq],
    )?;
    Ok(zeilen
        .iter()
        .map(|r| {
            let seq: i64 = r.get(0);
            let prev: Vec<u8> = r.get(2);
            let schema: i16 = r.get(4);
            let zeit: Timestamp = r.get(5);
            let hash: Vec<u8> = r.get(8);
            Gespeichert {
                ereignis: Ereignis {
                    seq: u64::try_from(seq).unwrap_or(0),
                    event_id: r.get(1),
                    prev_hash: fest32(&prev),
                    typ: r.get(3),
                    schema_version: u16::try_from(schema).unwrap_or(0),
                    zeitpunkt_us: zeit.as_microsecond(),
                    geschaefts_ref: r.get(6),
                    payload_kanon: r.get(7),
                },
                hash: fest32(&hash),
            }
        })
        .collect())
}

/// Ungültige Längen ergeben Nullen; die Kettenprüfung meldet das als Bruch.
fn fest32(v: &[u8]) -> [u8; 32] {
    v.try_into().unwrap_or([0u8; 32])
}

/// Schreibt das Journal ab `ab_seq` als JSON Lines im Format, das
/// `ppc-verify kette` liest (ein Ereignis je Zeile, Felder des Hash-Vertrags v1).
pub fn export_jsonl<C: GenericClient, W: std::io::Write>(
    c: &mut C,
    ab_seq: i64,
    aus: &mut W,
) -> Result<u64, ExportFehler> {
    let mut n = 0u64;
    let belege = beleg_hashes(c, ab_seq)?;
    for g in lesen(c, ab_seq)? {
        let e = &g.ereignis;
        let docs: Vec<String> = belege
            .iter()
            .filter(|(s, _)| *s as u64 == e.seq)
            .flat_map(|(_, v)| v.iter().map(hex::encode))
            .collect();
        let zeile = ExportZeile {
            seq: e.seq,
            event_id: e.event_id.to_string(),
            prev_hash: hex::encode(e.prev_hash),
            typ: &e.typ,
            schema_version: e.schema_version,
            zeitpunkt_us: e.zeitpunkt_us,
            geschaefts_ref: &e.geschaefts_ref,
            payload_kanon: std::str::from_utf8(&e.payload_kanon)
                .map_err(|_| ExportFehler::KeinUtf8(e.seq))?,
            hash: hex::encode(g.hash),
            doc_sha256: docs,
        };
        let text =
            serde_json::to_string(&zeile).map_err(|f| ExportFehler::Schreiben(f.to_string()))?;
        writeln!(aus, "{text}").map_err(|f| ExportFehler::Schreiben(f.to_string()))?;
        n += 1;
    }
    Ok(n)
}

#[derive(serde::Serialize)]
struct ExportZeile<'a> {
    seq: u64,
    event_id: String,
    prev_hash: String,
    typ: &'a str,
    schema_version: u16,
    zeitpunkt_us: i64,
    geschaefts_ref: &'a str,
    payload_kanon: &'a str,
    hash: String,
    doc_sha256: Vec<String>,
}

#[derive(Debug)]
pub enum ExportFehler {
    Datenbank(postgres::Error),
    KeinUtf8(u64),
    Schreiben(String),
}

impl std::fmt::Display for ExportFehler {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Datenbank(e) => write!(f, "Datenbank: {e}"),
            Self::KeinUtf8(s) => write!(f, "seq {s}: payload_kanon ist kein UTF-8"),
            Self::Schreiben(e) => write!(f, "Schreiben: {e}"),
        }
    }
}

impl std::error::Error for ExportFehler {}

impl From<postgres::Error> for ExportFehler {
    fn from(e: postgres::Error) -> Self {
        Self::Datenbank(e)
    }
}

/// `seq` und die Beleg-Hashes dieses Ereignisses.
pub type BelegeJeEreignis = (i64, Vec<Vec<u8>>);

/// Beleg-Hashes je Ereignis ab `ab_seq` (nur Ereignisse mit Belegen).
pub fn beleg_hashes<C: GenericClient>(
    c: &mut C,
    ab_seq: i64,
) -> Result<Vec<BelegeJeEreignis>, postgres::Error> {
    Ok(c.query(
        "SELECT seq, doc_sha256 FROM journal.ereignis
          WHERE seq >= $1 AND doc_sha256 IS NOT NULL ORDER BY seq",
        &[&ab_seq],
    )?
    .iter()
    .map(|r| (r.get(0), r.get(1)))
    .collect())
}
