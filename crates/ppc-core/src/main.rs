//! `ppc-core`: Katalog, Preis, Kunde, Auftrag, Beleg, Zahlung … (ShopPlan Kap. 02).
//!
//! Stand Stufe 0 / Woche 1 (Fundament): Datenbank-Migrationen und Journal-Export.
//!
//! ```text
//! PPC_DATABASE_URL=postgres://… ppc-core migrieren
//! PPC_DATABASE_URL=postgres://… ppc-core zuruecknehmen
//! PPC_DATABASE_URL=postgres://… ppc-core journal-export > journal.jsonl
//! ppc-core --version
//! ```
//!
//! Über das Netz nur mit TLS 1.3 und X25519MLKEM768 (ADR-30):
//! `PPC_DATABASE_CA` = Wurzelzertifikate (PEM); `PPC_DATABASE_TLS_RUECKFALL=1`
//! erlaubt den gezählten klassischen Rückfall. Ohne TLS nur über einen
//! lokalen Unix-Socket (Host beginnt mit `/`).

use std::process::ExitCode;

use ppc_db::migration;
use ppc_db::verbindung;

fn main() -> ExitCode {
    let befehl = std::env::args().nth(1).unwrap_or_default();
    match befehl.as_str() {
        "--version" => {
            println!("ppc-core {}", env!("CARGO_PKG_VERSION"));
            ExitCode::SUCCESS
        }
        "migrieren" | "zuruecknehmen" | "journal-export" => mit_datenbank(&befehl),
        _ => {
            eprintln!("Aufruf: ppc-core migrieren | zuruecknehmen | journal-export | --version");
            ExitCode::from(2)
        }
    }
}

fn mit_datenbank(befehl: &str) -> ExitCode {
    let Ok(url) = std::env::var("PPC_DATABASE_URL") else {
        eprintln!("PPC_DATABASE_URL fehlt");
        return ExitCode::from(2);
    };
    let mut c = match verbindung::verbinden_aus_umgebung(&url) {
        Ok(c) => c,
        Err(e) => {
            eprintln!("{e}");
            return ExitCode::from(1);
        }
    };
    if befehl == "journal-export" {
        // JSON Lines auf stdout, prüfbar mit `ppc-verify kette <datei>`.
        let mut aus = std::io::BufWriter::new(std::io::stdout().lock());
        return match ppc_db::journal::export_jsonl(&mut c, 1, &mut aus) {
            Ok(n) => {
                eprintln!("{n} Ereignisse exportiert");
                ExitCode::SUCCESS
            }
            Err(e) => {
                eprintln!("{e}");
                ExitCode::from(1)
            }
        };
    }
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
