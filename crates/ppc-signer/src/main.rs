//! ```text
//! ppc-signer schluessel-erzeugen <id> <zweck> <ordner>
//!     legt <id>.geheim.json (0600) und <id>.oeffentlich.json an
//! ppc-signer siegeln <geheim.json> <zustandsordner> < siegelkoerper.json > siegel.json
//! ```
//! Zwecke: journal, seitenmanifest, buerf, release.

use std::io::Read;
use std::process::ExitCode;

use ppc_siegel::{Schluesselpaar, Siegelkoerper, Zweck};
use ppc_signer::Signierer;

fn main() -> ExitCode {
    let a: Vec<String> = std::env::args().skip(1).collect();
    let ergebnis = match a.iter().map(String::as_str).collect::<Vec<_>>().as_slice() {
        ["--version"] => {
            println!("ppc-signer {}", env!("CARGO_PKG_VERSION"));
            Ok(())
        }
        ["schluessel-erzeugen", id, zweck, ordner] => erzeugen(id, zweck, ordner),
        ["siegeln", geheim, ordner] => siegeln(geheim, ordner),
        _ => Err("Aufruf: ppc-signer schluessel-erzeugen <id> <zweck> <ordner> | siegeln <geheim.json> <zustandsordner>".into()),
    };
    match ergebnis {
        Ok(()) => ExitCode::SUCCESS,
        Err(e) => {
            eprintln!("{e}");
            ExitCode::from(1)
        }
    }
}

fn erzeugen(id: &str, zweck: &str, ordner: &str) -> Result<(), String> {
    let zweck: Zweck = serde_json::from_value(serde_json::Value::String(zweck.into()))
        .map_err(|_| format!("unbekannter Zweck {zweck}"))?;
    let paar = Schluesselpaar::erzeugen(id, zweck)?;
    let dir = std::path::Path::new(ordner);
    std::fs::create_dir_all(dir).map_err(|e| e.to_string())?;
    let geheim = dir.join(format!("{id}.geheim.json"));
    if geheim.exists() {
        return Err(format!("{} gibt es schon", geheim.display()));
    }
    schreiben_0600(&geheim, paar.als_json_geheim().as_bytes())?;
    let oeff = serde_json::to_string_pretty(&paar.oeffentlich()?).map_err(|e| e.to_string())?;
    std::fs::write(dir.join(format!("{id}.oeffentlich.json")), oeff).map_err(|e| e.to_string())?;
    eprintln!("Schlüssel {id} angelegt in {ordner}");
    Ok(())
}

#[cfg(unix)]
fn schreiben_0600(p: &std::path::Path, b: &[u8]) -> Result<(), String> {
    use std::io::Write;
    use std::os::unix::fs::OpenOptionsExt;
    let mut f = std::fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .mode(0o600)
        .open(p)
        .map_err(|e| e.to_string())?;
    f.write_all(b).map_err(|e| e.to_string())
}

#[cfg(not(unix))]
fn schreiben_0600(p: &std::path::Path, b: &[u8]) -> Result<(), String> {
    std::fs::write(p, b).map_err(|e| e.to_string())
}

fn siegeln(geheim: &str, ordner: &str) -> Result<(), String> {
    let text = std::fs::read_to_string(geheim).map_err(|e| format!("{geheim}: {e}"))?;
    let paar = Schluesselpaar::aus_json(&text)?;
    let mut ein = String::new();
    std::io::stdin()
        .read_to_string(&mut ein)
        .map_err(|e| e.to_string())?;
    let k: Siegelkoerper = serde_json::from_str(&ein).map_err(|e| e.to_string())?;
    let s = Signierer::neu(paar, ordner)
        .and_then(|s| s.siegel_signieren(&k))
        .map_err(|e| e.to_string())?;
    println!(
        "{}",
        serde_json::to_string_pretty(&s).map_err(|e| e.to_string())?
    );
    Ok(())
}
