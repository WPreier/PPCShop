// Co-author: OpenAI Codex
//! Deposit of documents in the database (migration 0009) with hash in the journal.
//!
//! [`ablegen`] runs in the transaction of the caller:
//!
//! 1. Check the calculation and mandatory information with a placeholder number. Missing
//!    something, no number is consumed.
//! 2. Number from the number circle (`beleg.naechste_nummer`, complete:
//!    the transaction has been rolled back, the number has not been assigned either).
//! 3. Create PDF/A-3b and E-bill.
//! 4. `beleg.beleg` and `beleg.datei` writing (only INSERT; UPDATE, DELETE
//!    and TRUNCATE rejects the database).
//! 5. Ereignis `RECHNUNG_ERSTELLT` (bzw. Art) mit dem SHA-256 des PDFs als
//!    Book receipt hash; it goes into the Merkle tree of the daily seal.
//!
//! Role: `ppc_core`.

use jiff::Timestamp;
use postgres::Transaction;
use serde_json::json;
use sha2::{Digest, Sha256};
use uuid::Uuid;

use crate::modell::Beleg;
use crate::{Ausgabe, Fehler};

fn db(e: postgres::Error) -> Fehler {
    Fehler::Ablage(
        e.as_db_error()
            .map(|d| d.message().to_string())
            .unwrap_or_else(|| e.to_string()),
    )
}

/// Result of the storage.
#[derive(Debug, Clone)]
pub struct Abgelegt {
    pub beleg: Beleg,
    pub ausgabe: Ausgabe,
    pub event_id: Uuid,
    pub seq: i64,
}

/// Gives the number, creates the receipt and puts it down with journal event.
pub fn ablegen(
    tx: &mut Transaction<'_>,
    mut b: Beleg,
    actor: &str,
    jetzt: Timestamp,
) -> Result<Abgelegt, Fehler> {
    // 1. Pre-examination without a number.
    b.nummer = format!("{}-{}-999999", b.art.kreis(), b.datum.year());
    let s = crate::rechnen(&b).map_err(|_| Fehler::Rechnen)?;
    let m = crate::pflicht::pruefen(&b, &s);
    if !m.is_empty() {
        return Err(Fehler::Pflicht(m));
    }
    // 2. Number.
    let nummer: String = tx
        .query_one(
            "SELECT beleg.naechste_nummer($1, $2)",
            &[&b.art.kreis(), &i32::from(b.datum.year())],
        )
        .map_err(db)?
        .get(0);
    b.nummer = nummer;
    // 3. Generate.
    let a = crate::erzeugen(&b)?;
    // 4. Drop it.
    let modell = serde_json::to_value(&b).map_err(|e| Fehler::Ablage(e.to_string()))?;
    let modell_sha: [u8; 32] = Sha256::digest(
        ppc_journal::kanon::kanonisch(&modell).map_err(|e| Fehler::Ablage(e.to_string()))?,
    )
    .into();
    let event_id = Uuid::new_v4();
    let bezug: Vec<String> = b.bezug.iter().map(|r| r.nummer.clone()).collect();
    let kunde = b.kaeufer.kennung.clone().unwrap_or_default();
    tx.execute(
        "INSERT INTO beleg.beleg (nummer, art, datum, kunde, zahlungsreferenz, netto_cent,
             steuer_cent, brutto_cent, zahlbar_cent, waehrung, modell_fassung, modell,
             modell_sha256, vorlage, pdf_sha256, bezug, event_id, erstellt, erstellt_von)
         VALUES ($1, $2, $3, $4, beleg.zahlungsreferenz($1), $5, $6, $7, $8, $9, $10, $11,
             $12, $13, $14, $15, $16, $17, $18)",
        &[
            &b.nummer,
            &format!("{:?}", b.art).to_lowercase(),
            &b.datum,
            &kunde,
            &a.summen.netto,
            &a.summen.steuer,
            &a.summen.brutto,
            &a.summen.zahlbar,
            &b.waehrung,
            &b.modell,
            &modell,
            &modell_sha.as_slice(),
            &a.vorlage,
            &a.pdf.sha256.as_slice(),
            &bezug,
            &event_id,
            &jetzt,
            &actor,
        ],
    )
    .map_err(db)?;
    for d in std::iter::once(&a.pdf).chain(&a.xml) {
        tx.execute(
            "INSERT INTO beleg.datei (nummer, name, mime, sha256, inhalt, eingebettet)
             VALUES ($1, $2, $3, $4, $5, $6)",
            &[
                &b.nummer,
                &d.name,
                &d.mime,
                &d.sha256.as_slice(),
                &d.inhalt,
                &d.eingebettet,
            ],
        )
        .map_err(db)?;
    }
    // 5. Journal.
    let dateien: serde_json::Map<String, serde_json::Value> = std::iter::once(&a.pdf)
        .chain(&a.xml)
        .map(|d| (d.name.clone(), json!(hex::encode(d.sha256))))
        .collect();
    let inhalt = json!({
        "nummer": b.nummer,
        "art": format!("{:?}", b.art).to_lowercase(),
        "datum": b.datum.to_string(),
        "kunde": kunde,
        "zahlungsreferenz": crate::zahlungsreferenz(&b.nummer),
        "netto_cent": a.summen.netto,
        "steuer_cent": a.summen.steuer,
        "brutto_cent": a.summen.brutto,
        "zahlbar_cent": a.summen.zahlbar,
        "waehrung": b.waehrung,
        "bezug": bezug,
        "modell": b.modell,
        "modell_sha256": hex::encode(modell_sha),
        "vorlage": a.vorlage,
        "dateien": dateien,
    });
    let antrag = ppc_db::journal::Antrag {
        event_id,
        typ: b.art.journal_typ().into(),
        schema_version: 1,
        business_date: b.datum,
        actor: actor.into(),
        payload_kanon: ppc_journal::kanon::kanonisch(&inhalt)
            .map_err(|e| Fehler::Ablage(e.to_string()))?,
        geschaefts_ref: b.nummer.clone(),
        vorgang_id: None,
        refs_event_id: None,
        doc_sha256: vec![a.pdf.sha256.to_vec()],
    };
    let g = ppc_db::journal::buchen(tx, &antrag).map_err(db)?;
    Ok(Abgelegt {
        beleg: b,
        ausgabe: a,
        event_id,
        seq: g.seq,
    })
}

/// Read the saved PDF of a document.
pub fn pdf_lesen(tx: &mut Transaction<'_>, nummer: &str) -> Result<Option<Vec<u8>>, Fehler> {
    Ok(tx
        .query_opt(
            "SELECT d.inhalt FROM beleg.datei d JOIN beleg.beleg b USING (nummer)
              WHERE d.nummer = $1 AND d.name = b.nummer || '.pdf'",
            &[&nummer],
        )
        .map_err(db)?
        .map(|r| r.get(0)))
}

/// Prüft einen abgelegten Beleg gegen das Journal: Hash des gespeicherten
/// PDFs = Hash in `beleg.beleg` = Beleg-Hash des Ereignisses.
pub fn nachpruefen(tx: &mut Transaction<'_>, nummer: &str) -> Result<bool, Fehler> {
    let Some(r) = tx
        .query_opt(
            "SELECT b.pdf_sha256, d.inhalt, e.doc_sha256, e.event_type
               FROM beleg.beleg b
               JOIN beleg.datei d ON d.nummer = b.nummer AND d.name = b.nummer || '.pdf'
               JOIN journal.ereignis e ON e.event_id = b.event_id
              WHERE b.nummer = $1",
            &[&nummer],
        )
        .map_err(db)?
    else {
        return Ok(false);
    };
    let gespeichert: Vec<u8> = r.get(0);
    let inhalt: Vec<u8> = r.get(1);
    let journal: Option<Vec<Vec<u8>>> = r.get(2);
    let neu: [u8; 32] = Sha256::digest(&inhalt).into();
    Ok(gespeichert == neu && journal.is_some_and(|j| j.iter().any(|h| *h == neu)))
}

/// Legt alle noch nicht archivierten Dateien der Belege im WORM-Speicher ab
/// (Compliance-Sperre bis Ende des siebenten Folgejahres, Kap. 06) und
/// vermerkt jede Ablage in `beleg.archiv`. Wiederholbar: schon abgelegte
/// Dateien werden übersprungen, gleiche Inhalte im Speicher nicht doppelt
/// geschrieben. Schlüssel: `belege/<Jahr>/<Nummer>/<Datei>`.
pub fn worm_ablegen(
    tx: &mut Transaction<'_>,
    agent: &ppc_netz::ureq::Agent,
    zugang: &ppc_worm::Zugang,
    jetzt: Timestamp,
) -> Result<Vec<String>, Fehler> {
    let offen = tx
        .query(
            "SELECT d.nummer, d.name, d.inhalt, d.sha256, b.datum
               FROM beleg.datei d
               JOIN beleg.beleg b USING (nummer)
               LEFT JOIN beleg.archiv a USING (nummer, name)
              WHERE a.nummer IS NULL
              ORDER BY d.nummer, d.name",
            &[],
        )
        .map_err(db)?;
    let mut abgelegt = Vec::new();
    for r in offen {
        let nummer: String = r.get(0);
        let name: String = r.get(1);
        let inhalt: Vec<u8> = r.get(2);
        let sha: Vec<u8> = r.get(3);
        let datum: jiff::civil::Date = r.get(4);
        let schluessel = format!("belege/{}/{nummer}/{name}", datum.year());
        let bis = ppc_worm::frist_bis(datum.year());
        let o = ppc_worm::ablegen(agent, zugang, &schluessel, &inhalt, &bis, jetzt)
            .map_err(|e| Fehler::Ablage(e.0))?;
        if o.sha256 != hex::encode(&sha) {
            return Err(Fehler::Ablage(format!(
                "{schluessel}: Hash im Speicher passt nicht"
            )));
        }
        tx.execute(
            "INSERT INTO beleg.archiv (nummer, name, schluessel, version, sha256, bis, abgelegt)
             VALUES ($1, $2, $3, $4, $5, $6, $7)",
            &[
                &nummer,
                &name,
                &schluessel,
                &o.version,
                &sha,
                &o.bis,
                &jetzt,
            ],
        )
        .map_err(db)?;
        abgelegt.push(schluessel);
    }
    Ok(abgelegt)
}
