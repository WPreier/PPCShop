// Co-Autor: OpenAI Codex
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
//! Ablauf `zeitstempeln`: für jedes Siegel ohne Zeitstempel einen
//! qualifizierten Zeitstempel (RFC 3161) über den Siegel-Hash holen, prüfen,
//! in `journal.zeitstempel` ablegen und als `siegel-NNNNNN.tsr` schreiben.
//!
//! Ablauf `worm_ablegen`: Siegeldatei und Zeitstempel mit Compliance-Sperre
//! bis Ende des siebenten Folgejahres in den WORM-Speicher legen und
//! SIEGEL_VEROEFFENTLICHT (Art `worm`) buchen.
//!
//! Der Signierdienst läuft auf der Signier-VM ([`ppc_signer::client::Entfernt`])
//! oder für Tests und den Übergang im selben Prozess ([`ppc_signer::Signierer`]).

pub mod seals;
pub mod seite;

use std::path::Path;

use ppc_db::journal::{self, Antrag};
use ppc_db::postgres::Client;
use ppc_db::protokoll::{self, Export, ExportArt};
use ppc_siegel::Siegel;
use ppc_signer::SiegelSignieren;
use sha2::{Digest, Sha256};
use uuid::Uuid;

/// Siegelt den offenen Bereich. `None`, wenn seit dem letzten Siegel nichts gebucht wurde.
pub fn siegeln(
    c: &mut Client,
    signierer: &dyn SiegelSignieren,
    schluessel_id: &str,
    jetzt: jiff::Timestamp,
    aus: Option<&Path>,
) -> Result<Option<Siegel>, String> {
    let mut tx = c.transaction().map_err(|e| e.to_string())?;
    let Some(bereich) = ppc_db::siegel::offener_bereich(&mut tx).map_err(|e| e.to_string())? else {
        return Ok(None);
    };
    let koerper = bereich.koerper(&zeit_text(jetzt), schluessel_id);
    let siegel = signierer.signieren_lassen(&koerper)?;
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

/// Holt Zeitstempel über einen Siegel-Hash (Anbieter oder Test).
pub trait Stempler {
    fn stempeln(&self, hash: &[u8; 32]) -> Result<ppc_zeitstempel::Zeitstempel, String>;
}

/// Zeitstempeldienst über HTTP(S) (RFC 3161).
#[derive(Debug)]
pub struct TsaDienst {
    pub url: String,
    pub anker: Vec<Vec<u8>>,
    pub agent: ppc_netz::ureq::Agent,
}

impl Stempler for TsaDienst {
    fn stempeln(&self, hash: &[u8; 32]) -> Result<ppc_zeitstempel::Zeitstempel, String> {
        ppc_zeitstempel::holen(&self.agent, &self.url, hash, &self.anker).map_err(|e| e.to_string())
    }
}

fn tsr_datei(nr: i64) -> String {
    format!("siegel-{nr:06}.tsr")
}

/// Holt für jedes Siegel ohne Zeitstempel einen, legt ihn ab und schreibt
/// `siegel-NNNNNN.tsr` nach `aus`. Gibt die Nummern der gestempelten Siegel zurück.
/// Ein Fehler beim Anbieter bricht ab; die übrigen Siegel holt der nächste Lauf nach.
pub fn zeitstempeln(
    c: &mut Client,
    stempler: &dyn Stempler,
    aus: Option<&Path>,
) -> Result<Vec<i64>, String> {
    let offen = c
        .query(
            "SELECT s.nr, s.koerper_hash FROM journal.siegel s
              WHERE NOT EXISTS (SELECT 1 FROM journal.zeitstempel z WHERE z.siegel_nr = s.nr)
              ORDER BY s.nr",
            &[],
        )
        .map_err(|e| fehler(&e))?;
    let mut fertig = Vec::new();
    for r in offen {
        let nr: i64 = r.get(0);
        let h: Vec<u8> = r.get(1);
        let hash: [u8; 32] = h
            .as_slice()
            .try_into()
            .map_err(|_| "Siegel-Hash".to_string())?;
        let z = stempler.stempeln(&hash)?;
        let zeit: jiff::Timestamp = z.zeit.parse().map_err(|e| format!("{e}"))?;
        c.execute(
            "SELECT journal.zeitstempel_ablegen($1, $2, $3, $4, $5, $6, $7)",
            &[
                &nr,
                &h,
                &z.token,
                &zeit,
                &z.tsa,
                &z.seriennummer,
                &z.richtlinie,
            ],
        )
        .map_err(|e| fehler(&e))?;
        if let Some(o) = aus {
            std::fs::create_dir_all(o).map_err(|e| e.to_string())?;
            std::fs::write(o.join(tsr_datei(nr)), &z.token).map_err(|e| e.to_string())?;
        }
        fertig.push(nr);
    }
    Ok(fertig)
}

/// Schreibt alle abgelegten Zeitstempel als `siegel-NNNNNN.tsr` (holt fehlende Dateien nach).
pub fn zeitstempel_export(c: &mut Client, aus: &Path) -> Result<usize, String> {
    std::fs::create_dir_all(aus).map_err(|e| e.to_string())?;
    let z = c
        .query(
            "SELECT siegel_nr, token FROM journal.zeitstempel ORDER BY siegel_nr",
            &[],
        )
        .map_err(|e| fehler(&e))?;
    for r in &z {
        let nr: i64 = r.get(0);
        let t: Vec<u8> = r.get(1);
        std::fs::write(aus.join(tsr_datei(nr)), t).map_err(|e| e.to_string())?;
    }
    Ok(z.len())
}

/// WORM-Speicher mit Zugang.
#[derive(Debug)]
pub struct Worm {
    pub zugang: ppc_worm::Zugang,
    pub agent: ppc_netz::ureq::Agent,
}

/// Legt Siegel (und, falls vorhanden, ihren Zeitstempel) in den WORM-Speicher
/// und bucht SIEGEL_VEROEFFENTLICHT (Art `worm`). Mit `zeitstempel_pflicht`
/// wartet ein Siegel ohne Zeitstempel auf den nächsten Lauf.
pub fn worm_ablegen(
    c: &mut Client,
    w: &Worm,
    ordner: &Path,
    zeitstempel_pflicht: bool,
    heute: jiff::civil::Date,
    jetzt: jiff::Timestamp,
) -> Result<Vec<i64>, String> {
    let offen = c
        .query(
            "SELECT s.nr, z.token FROM journal.siegel s
               LEFT JOIN journal.zeitstempel z ON z.siegel_nr = s.nr
              WHERE NOT EXISTS (SELECT 1 FROM journal.export x
                                 WHERE x.art = 'worm' AND x.siegel_nr = s.nr)
              ORDER BY s.nr",
            &[],
        )
        .map_err(|e| fehler(&e))?;
    let mut fertig = Vec::new();
    for r in offen {
        let nr: i64 = r.get(0);
        let token: Option<Vec<u8>> = r.get(1);
        if token.is_none() && zeitstempel_pflicht {
            continue;
        }
        let name = format!("siegel-{nr:06}.json");
        let datei = std::fs::read(ordner.join(&name)).map_err(|e| format!("{name}: {e}"))?;
        let s: Siegel = serde_json::from_slice(&datei).map_err(|e| format!("{name}: {e}"))?;
        let jahr: i16 = s
            .siegel
            .erstellt
            .get(..4)
            .and_then(|j| j.parse().ok())
            .ok_or_else(|| format!("{name}: Jahr"))?;
        let bis = ppc_worm::frist_bis(jahr);
        if let Some(t) = &token {
            ppc_worm::ablegen(
                &w.agent,
                &w.zugang,
                &format!("siegel/{}", tsr_datei(nr)),
                t,
                &bis,
                jetzt,
            )
            .map_err(|e| e.to_string())?;
        }
        let o = ppc_worm::ablegen(
            &w.agent,
            &w.zugang,
            &format!("siegel/{name}"),
            &datei,
            &bis,
            jetzt,
        )
        .map_err(|e| e.to_string())?;
        let ziel = format!(
            "worm:{}/{}@{}",
            w.zugang.bucket,
            o.schluessel,
            o.version.as_deref().unwrap_or("-")
        );
        veroeffentlicht(
            c,
            u64::try_from(nr).map_err(|e| e.to_string())?,
            &datei,
            ExportArt::Worm,
            &ziel,
            heute,
        )?;
        fertig.push(nr);
    }
    Ok(fertig)
}
