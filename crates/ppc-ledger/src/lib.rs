//! `ppc-ledger` siegelt das Journal (ShopPlan Kap. 06, O-79). Er schreibt selbst
//! keine Ereignisse; das tut `journal.buchen()` in der Transaktion von ppc-core.
//!
//! Ablauf `siegeln`: offenen Bereich bestimmen (seit dem letzten Siegel), Merkle-
//! Wurzel über die Beleg-Hashes bilden, vom Signierdienst signieren lassen
//! (prüft den Anschluss selbst noch einmal), über `journal.siegel_ablegen()`
//! ablegen und als Datei `siegel-NNNNNN.json` für die Veröffentlichung schreiben.
//!
//! Ablauf `veroeffentlicht`: nachdem die Siegeldatei im Repository
//! `ppcshop-siegel` (bzw. im WORM-Speicher) liegt, bucht ppc-ledger
//! SIEGEL_VEROEFFENTLICHT mit dem Hash der Datei und dem Ziel (Commit) und legt
//! die Zeile in `journal.export` ab. Die Antrags-UUID hängt nur von Siegel,
//! Art und Ziel ab: ein zweiter Lauf bucht nichts doppelt.
//!
//! Stand Woche 2: Der Signierdienst läuft im selben Prozess (Bibliothek
//! `ppc-signer`). Auf der eigenen Signier-VM mit HMAC-Anfragen folgt er mit
//! dem Netzbetrieb; die WORM-Ablage folgt mit der Zwischenlösung O-09.

pub mod seite;

use std::path::Path;

use ppc_db::journal::{self, Antrag};
use ppc_db::postgres::Client;
use ppc_db::protokoll::{self, Export, ExportArt};
use ppc_siegel::Siegel;
use ppc_signer::Signierer;
use sha2::{Digest, Sha256};
use uuid::Uuid;

/// Siegelt den offenen Bereich. `None`, wenn seit dem letzten Siegel nichts gebucht wurde.
pub fn siegeln(
    c: &mut Client,
    signierer: &Signierer,
    schluessel_id: &str,
    jetzt: jiff::Timestamp,
    aus: Option<&Path>,
) -> Result<Option<Siegel>, String> {
    let mut tx = c.transaction().map_err(|e| e.to_string())?;
    let Some(bereich) = ppc_db::siegel::offener_bereich(&mut tx).map_err(|e| e.to_string())? else {
        return Ok(None);
    };
    let koerper = bereich.koerper(&zeit_text(jetzt), schluessel_id);
    let siegel = signierer
        .siegel_signieren(&koerper)
        .map_err(|e| e.to_string())?;
    ppc_db::siegel::ablegen(&mut tx, &siegel).map_err(|e| e.to_string())?;
    tx.commit().map_err(|e| e.to_string())?;
    if let Some(ordner) = aus {
        veroeffentlichen(&siegel, ordner)?;
    }
    Ok(Some(siegel))
}

/// Namensraum der Antrags-UUIDs für SIEGEL_VEROEFFENTLICHT (UUID v5).
const NAMENSRAUM: Uuid = Uuid::from_u128(0x5050_4353_4945_4745_4c56_4552_4f45_4646);

/// Ergebnis von [`veroeffentlicht`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Veroeffentlichung {
    pub event_id: Uuid,
    pub seq: i64,
    /// `false`, wenn genau diese Veröffentlichung schon gebucht war.
    pub neu: bool,
}

/// Bucht SIEGEL_VEROEFFENTLICHT für Siegel `nr`, nachdem `datei` am Ziel liegt
/// (Rolle `ppc_ledger`). `ziel` ist z. B. `ppcshop-siegel@<commit>`.
pub fn veroeffentlicht(
    c: &mut Client,
    nr: u64,
    datei: &[u8],
    art: ExportArt,
    ziel: &str,
    heute: jiff::civil::Date,
) -> Result<Veroeffentlichung, String> {
    if art == ExportArt::Buerf {
        return Err("BuErf-Exporte bucht ppc-buerf".into());
    }
    let mut tx = c.transaction().map_err(|e| e.to_string())?;
    let nr_i = i64::try_from(nr).map_err(|e| e.to_string())?;
    let Some(z) = tx
        .query_opt(
            "SELECT von_seq, bis_seq, koerper_hash FROM journal.siegel WHERE nr = $1",
            &[&nr_i],
        )
        .map_err(|e| e.to_string())?
    else {
        return Err(format!("Siegel {nr} gibt es nicht"));
    };
    let (von, bis, koerper_hash): (i64, i64, Vec<u8>) = (z.get(0), z.get(1), z.get(2));
    // Die Datei muss genau das abgelegte Siegel enthalten.
    let s: Siegel = serde_json::from_slice(datei).map_err(|e| format!("Siegeldatei: {e}"))?;
    let h = s.siegel.hash().map_err(|e| e.to_string())?;
    if s.siegel.nr != nr || h.as_slice() != koerper_hash.as_slice() {
        return Err(format!("Siegeldatei passt nicht zu Siegel {nr}"));
    }
    let datei_sha256: [u8; 32] = Sha256::digest(datei).into();
    let event_id = Uuid::new_v5(
        &NAMENSRAUM,
        format!("{nr}|{}|{ziel}", art.als_text()).as_bytes(),
    );
    let payload = serde_json::json!({
        "siegel_nr": nr,
        "koerper_hash": hex::encode(&koerper_hash),
        "datei_sha256": hex::encode(datei_sha256),
        "art": art.als_text(),
        "ziel": ziel,
    });
    let antrag = Antrag {
        event_id,
        typ: "SIEGEL_VEROEFFENTLICHT".into(),
        schema_version: 1,
        business_date: heute,
        actor: "ppc-ledger".into(),
        payload_kanon: ppc_journal::kanon::kanonisch(&payload).map_err(|e| e.to_string())?,
        geschaefts_ref: format!("SIEGEL-{nr:06}"),
        vorgang_id: None,
        refs_event_id: None,
        doc_sha256: vec![datei_sha256.to_vec()],
    };
    let g = journal::buchen(&mut tx, &antrag).map_err(|e| fehler(&e))?;
    if g.neu {
        protokoll::export_ablegen(
            &mut tx,
            event_id,
            &Export {
                art,
                von_seq: von,
                bis_seq: bis,
                siegel_nr: Some(nr_i),
                datei_sha256,
                ziel: ziel.into(),
            },
        )
        .map_err(|e| fehler(&e))?;
    }
    tx.commit().map_err(|e| e.to_string())?;
    Ok(Veroeffentlichung {
        event_id,
        seq: g.seq,
        neu: g.neu,
    })
}

fn fehler(e: &ppc_db::postgres::Error) -> String {
    e.as_db_error()
        .map(|d| d.message().to_string())
        .unwrap_or_else(|| e.to_string())
}

/// Schreibt `siegel-NNNNNN.json` (Quelle für `/siegel/` und das Repository `ppcshop-siegel`).
pub fn veroeffentlichen(s: &Siegel, ordner: &Path) -> Result<(), String> {
    std::fs::create_dir_all(ordner).map_err(|e| e.to_string())?;
    let text = serde_json::to_string_pretty(s).map_err(|e| e.to_string())?;
    std::fs::write(
        ordner.join(format!("siegel-{:06}.json", s.siegel.nr)),
        text + "\n",
    )
    .map_err(|e| e.to_string())
}

fn zeit_text(t: jiff::Timestamp) -> String {
    let us = t.as_microsecond().rem_euclid(1_000_000);
    format!("{}.{us:06}Z", t.strftime("%Y-%m-%dT%H:%M:%S"))
}
