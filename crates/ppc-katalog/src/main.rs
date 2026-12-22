// Co-author: OpenAI Codex
//! ppc-feed import <supplier> <file> | --version

use std::process::ExitCode;

use ppc_db::verbindung;
use ppc_katalog::db::{self, Lauf, Zeit};

fn main() -> ExitCode {
    let a: Vec<String> = std::env::args().skip(1).collect();
    match a.iter().map(String::as_str).collect::<Vec<_>>().as_slice() {
        ["--version"] => {
            println!("ppc-feed {}", env!("CARGO_PKG_VERSION"));
            ExitCode::SUCCESS
        }
        ["import" | "einlesen", lieferant, datei] => einlesen(lieferant, datei),
        _ => {
            eprintln!("Usage: ppc-feed import <supplier> <file> | --version");
            ExitCode::from(2)
        }
    }
}

fn einlesen(lieferant: &str, datei: &str) -> ExitCode {
    let Ok(url) = std::env::var("PPC_DATABASE_URL") else {
        eprintln!("{}", ppc_sprache::text("PPC_DATABASE_URL fehlt"));
        return ExitCode::from(2);
    };
    let daten = match std::fs::read(datei) {
        Ok(d) => d,
        Err(e) => {
            eprintln!("{}", ppc_sprache::text(format!("{datei}: {e}")));
            return ExitCode::from(1);
        }
    };
    let ergebnis = verbindung::verbinden_aus_umgebung(&url)
        .map_err(|e| e.to_string())
        .and_then(|mut c| {
            let mut tx = c.transaction().map_err(|e| e.to_string())?;
            let l = db::preisliste_einlesen(&mut tx, lieferant, &daten, &Zeit::jetzt())?;
            tx.commit().map_err(|e| e.to_string())?;
            Ok(l)
        });
    match ergebnis {
        Ok(Lauf::Uebernommen {
            id,
            zeilen,
            hinweise,
        }) => {
            for h in &hinweise {
                eprintln!("{}", ppc_sprache::text(format!("Hinweis: {h}")));
            }
            println!(
                "{}",
                ppc_sprache::text(format!("Lauf {id}: {zeilen} Zeilen übernommen"))
            );
            ExitCode::SUCCESS
        }
        Ok(Lauf::Verworfen { id, gruende }) => {
            eprintln!(
                "{}",
                ppc_sprache::text(format!(
                    "Lauf {id} verworfen, alter Stand gilt: {}",
                    gruende.join("; ")
                ))
            );
            ExitCode::from(3)
        }
        Err(e) => {
            eprintln!("{}", ppc_sprache::text(e));
            ExitCode::from(1)
        }
    }
}
