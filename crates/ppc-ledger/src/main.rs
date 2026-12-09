//! ```text
//! ppc-ledger siegeln <ausgabeordner>
//! ppc-ledger siegel-export <ausgabeordner>     alle abgelegten Siegel als Dateien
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
        _ => Err("Aufruf: ppc-ledger siegeln <ordner> | siegel-export <ordner>".into()),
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
