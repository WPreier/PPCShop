//! `ppc-core`: Katalog, Preis, Kunde, Auftrag, Beleg, Zahlung … (ShopPlan Kap. 02).
//!
//! Stand Stufe 0 / Woche 1 (Fundament): nur Datenbank-Migrationen.
//!
//! ```text
//! PPC_DATABASE_URL=postgres://… ppc-core migrieren
//! PPC_DATABASE_URL=postgres://… ppc-core zuruecknehmen
//! ppc-core --version
//! ```

use std::process::ExitCode;

use ppc_db::migration;
use ppc_db::postgres::{Client, NoTls};

fn main() -> ExitCode {
    let befehl = std::env::args().nth(1).unwrap_or_default();
    match befehl.as_str() {
        "--version" => {
            println!("ppc-core {}", env!("CARGO_PKG_VERSION"));
            ExitCode::SUCCESS
        }
        "migrieren" | "zuruecknehmen" => mit_datenbank(&befehl),
        _ => {
            eprintln!("Aufruf: ppc-core migrieren | zuruecknehmen | --version");
            ExitCode::from(2)
        }
    }
}

fn mit_datenbank(befehl: &str) -> ExitCode {
    let Ok(url) = std::env::var("PPC_DATABASE_URL") else {
        eprintln!("PPC_DATABASE_URL fehlt");
        return ExitCode::from(2);
    };
    // TLS mit X25519MLKEM768 zur Datenbank folgt in Woche 1 mit sedat-kern (Kap. 14).
    let mut c = match Client::connect(&url, NoTls) {
        Ok(c) => c,
        Err(e) => {
            eprintln!("Datenbank: {e}");
            return ExitCode::from(1);
        }
    };
    let ergebnis = if befehl == "migrieren" {
        migration::migrieren(&mut c).map(|l| {
            format!(
                "angewendet {:?}, schon da {:?}, neuere Version {:?}",
                l.angewendet, l.schon_da, l.neuere
            )
        })
    } else {
        migration::zuruecknehmen(&mut c).map(|n| format!("Migration {n:04} zurückgenommen"))
    };
    match ergebnis {
        Ok(t) => {
            println!("{t}");
            ExitCode::SUCCESS
        }
        Err(e) => {
            eprintln!("{e}");
            ExitCode::from(1)
        }
    }
}
