//! Journal-Zugriff für ppc-core (Buchen) und Prüfprogramme (Lesen).

use chrono::{DateTime, NaiveDate, Utc};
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
    pub business_date: NaiveDate,
    pub actor: String,
    /// Kanonische Bytes (`ppc_journal::kanon::kanonisch`).
    pub payload_kanon: Vec<u8>,
    pub geschaefts_ref: String,
    pub vorgang_id: Option<Uuid>,
    pub refs_event_id: Option<Uuid>,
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
            p_vorgang_id => $8, p_refs_event_id => $9)",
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
            let zeit: DateTime<Utc> = r.get(5);
            let hash: Vec<u8> = r.get(8);
            Gespeichert {
                ereignis: Ereignis {
                    seq: u64::try_from(seq).unwrap_or(0),
                    event_id: r.get(1),
                    prev_hash: fest32(&prev),
                    typ: r.get(3),
                    schema_version: u16::try_from(schema).unwrap_or(0),
                    zeitpunkt_us: zeit.timestamp_micros(),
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
