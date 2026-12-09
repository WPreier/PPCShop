//! `ppc-ledger` siegelt das Journal (ShopPlan Kap. 06, O-79). Er schreibt selbst
//! keine Ereignisse; das tut `journal.buchen()` in der Transaktion von ppc-core.
//!
//! Ablauf `siegeln`: offenen Bereich bestimmen (seit dem letzten Siegel), Merkle-
//! Wurzel über die Beleg-Hashes bilden, vom Signierdienst signieren lassen
//! (prüft den Anschluss selbst noch einmal), über `journal.siegel_ablegen()`
//! ablegen und als Datei `siegel-NNNNNN.json` für die Veröffentlichung schreiben.
//!
//! Stand Woche 2: Der Signierdienst läuft im selben Prozess (Bibliothek
//! `ppc-signer`). Auf der eigenen Signier-VM mit HMAC-Anfragen folgt er mit
//! dem Netzbetrieb; die WORM-Ablage folgt mit der Zwischenlösung O-09.

use std::path::Path;

use ppc_db::postgres::Client;
use ppc_siegel::Siegel;
use ppc_signer::Signierer;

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
