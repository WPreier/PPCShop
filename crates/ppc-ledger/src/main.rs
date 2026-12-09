//! ```text
//! ppc-ledger siegeln <ausgabeordner>
//! ppc-ledger siegel-export <ausgabeordner>     alle abgelegten Siegel als Dateien
//! ppc-ledger siegel-seite <siegelordner> <index.html>   öffentliche Seite /siegel/
//! ppc-ledger veroeffentlicht <siegeldatei> <siegel_repo|worm> <ziel>
//!                                              bucht SIEGEL_VEROEFFENTLICHT (z. B. ziel = ppcshop-siegel@<commit>)
//! ```
//! Umgebung: `PPC_DATABASE_URL` (Rolle ppc_ledger), `PPC_DATABASE_CA` für TLS,
//! `PPC_SIGNER_SCHLUESSEL` (geheime Schlüsseldatei), `PPC_SIGNER_ZUSTAND` (Ordner).

use std::path::Path;
use std::process::ExitCode;

fn main() -> ExitCode {
    let a: Vec<String> = std::env::args().skip(1).collect();
    let r = match a.iter().map(String::as_str).collect::<Vec<_>>().as_slice() {
        ["--version"] => {
            println!("ppc-ledger {}", env!("CARGO_PKG_VERSION"));
            Ok(())
        }
        ["siegeln", aus] => siegeln(aus),
        ["siegel-export", aus] => export(aus),
        ["veroeffentlicht", datei, art, ziel] => veroeffentlicht(datei, art, ziel),
        ["siegel-seite", ordner, aus] => siegel_seite(ordner, aus),
        _ => Err(
            "Aufruf: ppc-ledger siegeln <ordner> | siegel-export <ordner> \
                  | siegel-seite <ordner> <index.html> \
                  | veroeffentlicht <siegeldatei> <siegel_repo|worm> <ziel>"
                .into(),
        ),
    };
    match r {
        Ok(()) => ExitCode::SUCCESS,
        Err(e) => {
            eprintln!("{e}");
            ExitCode::from(1)
        }
    }
}

fn umgebung(n: &str) -> Result<String, String> {
    std::env::var(n).map_err(|_| format!("{n} fehlt"))
}

fn siegeln(aus: &str) -> Result<(), String> {
    let mut c = ppc_db::verbindung::verbinden_aus_umgebung(&umgebung("PPC_DATABASE_URL")?)?;
    let pfad = umgebung("PPC_SIGNER_SCHLUESSEL")?;
    let paar = ppc_siegel::Schluesselpaar::aus_json(
        &std::fs::read_to_string(&pfad).map_err(|e| format!("{pfad}: {e}"))?,
    )?;
    let id = paar.id.clone();
    let signierer = ppc_signer::Signierer::neu(paar, umgebung("PPC_SIGNER_ZUSTAND")?)
        .map_err(|e| e.to_string())?;
    match ppc_ledger::siegeln(
        &mut c,
        &signierer,
        &id,
        jiff::Timestamp::now(),
        Some(Path::new(aus)),
    )? {
        Some(s) => println!(
            "Siegel {} über seq {} bis {} ({} Belege)",
            s.siegel.nr, s.siegel.von_seq, s.siegel.bis_seq, s.siegel.anzahl_belege
        ),
        None => println!("nichts zu siegeln"),
    }
    Ok(())
}

fn export(aus: &str) -> Result<(), String> {
    let mut c = ppc_db::verbindung::verbinden_aus_umgebung(&umgebung("PPC_DATABASE_URL")?)?;
    let alle = ppc_db::siegel::alle(&mut c).map_err(|e| e.to_string())?;
    for s in &alle {
        ppc_ledger::veroeffentlichen(s, Path::new(aus))?;
    }
    println!("{} Siegel geschrieben", alle.len());
    Ok(())
}

fn veroeffentlicht(datei: &str, art: &str, ziel: &str) -> Result<(), String> {
    use ppc_db::protokoll::ExportArt;
    let art = match art {
        "siegel_repo" => ExportArt::SiegelRepo,
        "worm" => ExportArt::Worm,
        _ => return Err(format!("unbekannte Art {art} (siegel_repo oder worm)")),
    };
    let bytes = std::fs::read(datei).map_err(|e| format!("{datei}: {e}"))?;
    let s: ppc_siegel::Siegel =
        serde_json::from_slice(&bytes).map_err(|e| format!("{datei}: {e}"))?;
    let mut c = ppc_db::verbindung::verbinden_aus_umgebung(&umgebung("PPC_DATABASE_URL")?)?;
    // Fachliches Datum in UTC; der Timer läuft nachts, der Tag ist derselbe wie in Wien.
    let heute = jiff::tz::Offset::UTC
        .to_datetime(jiff::Timestamp::now())
        .date();
    let v = ppc_ledger::veroeffentlicht(&mut c, s.siegel.nr, &bytes, art, ziel, heute)?;
    if v.neu {
        println!("Siegel {} veröffentlicht: seq {}", s.siegel.nr, v.seq);
    } else {
        println!(
            "Siegel {} war schon als veröffentlicht gebucht (seq {})",
            s.siegel.nr, v.seq
        );
    }
    Ok(())
}

/// Liest alle `siegel-*.json` eines Ordners und schreibt die Seite; braucht keine Datenbank.
fn siegel_seite(ordner: &str, aus: &str) -> Result<(), String> {
    let mut pfade: Vec<_> = std::fs::read_dir(ordner)
        .map_err(|e| format!("{ordner}: {e}"))?
        .filter_map(|e| e.ok().map(|e| e.path()))
        .filter(|p| {
            p.file_name()
                .and_then(|n| n.to_str())
                .is_some_and(|n| n.starts_with("siegel-") && n.ends_with(".json"))
        })
        .collect();
    pfade.sort();
    let mut alle = Vec::with_capacity(pfade.len());
    for p in &pfade {
        let t = std::fs::read(p).map_err(|e| format!("{}: {e}", p.display()))?;
        let s: ppc_siegel::Siegel =
            serde_json::from_slice(&t).map_err(|e| format!("{}: {e}", p.display()))?;
        alle.push(s);
    }
    alle.sort_by_key(|s| s.siegel.nr);
    let relativ = Path::new(ordner)
        .file_name()
        .and_then(|n| n.to_str())
        .map(|n| format!("{n}/"))
        .unwrap_or_default();
    let html = ppc_ledger::seite::seite(&alle, &relativ)?;
    std::fs::write(aus, html).map_err(|e| format!("{aus}: {e}"))?;
    println!("Seite mit {} Siegeln geschrieben", alle.len());
    Ok(())
}
