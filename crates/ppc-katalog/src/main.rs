//! `ppc-feed`: liest eine Preisliste eines Distributors ein (A-25, Kap. 07).
//!
//! ```text
//! PPC_DATABASE_URL=… ppc-feed einlesen <lieferant> <datei>
//! ppc-feed --version
//! ```
//!
//! Läuft als eigener Systembenutzer mit der Datenbankrolle `ppc_feed`, die
//! nur das Staging schreiben darf (`einkauf.lauf`, `einkauf.angebot`). Das
//! Neuberechnen der Preise macht danach `ppc-core preise-berechnen <lieferant>`.
//! Exit-Code 0: übernommen, 3: verworfen (alter Stand gilt), 1: Fehler, 2: Aufruf.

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
        ["einlesen", lieferant, datei] => einlesen(lieferant, datei),
        _ => {
            eprintln!("Aufruf: ppc-feed einlesen <lieferant> <datei> | --version");
            ExitCode::from(2)
        }
    }
}

fn einlesen(lieferant: &str, datei: &str) -> ExitCode {
    let Ok(url) = std::env::var("PPC_DATABASE_URL") else {
        eprintln!("PPC_DATABASE_URL fehlt");
        return ExitCode::from(2);
    };
    let daten = match std::fs::read(datei) {
        Ok(d) => d,
        Err(e) => {
            eprintln!("{datei}: {e}");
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
                eprintln!("Hinweis: {h}");
            }
            println!("Lauf {id}: {zeilen} Zeilen übernommen");
            ExitCode::SUCCESS
        }
        Ok(Lauf::Verworfen { id, gruende }) => {
            eprintln!(
                "Lauf {id} verworfen, alter Stand gilt: {}",
                gruende.join("; ")
            );
            ExitCode::from(3)
        }
        Err(e) => {
            eprintln!("{e}");
            ExitCode::from(1)
        }
    }
}
