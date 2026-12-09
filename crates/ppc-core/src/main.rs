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
use ppc_db::postgres::{Client, Config, NoTls, config::Host};
use ppc_db::verbindung::{self, Schluesselaustausch, TlsEinstellung};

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
    let mut c = match verbinden(&url) {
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

fn verbinden(url: &str) -> Result<Client, String> {
    if let Ok(pfad) = std::env::var("PPC_DATABASE_CA") {
        let wurzeln_pem = std::fs::read(&pfad).map_err(|e| format!("{pfad}: {e}"))?;
        let rueckfall_erlaubt = std::env::var("PPC_DATABASE_TLS_RUECKFALL").as_deref() == Ok("1");
        let (c, art) = verbindung::verbinden(
            url,
            &TlsEinstellung {
                wurzeln_pem,
                rueckfall_erlaubt,
            },
        )
        .map_err(|e| e.to_string())?;
        if art == Schluesselaustausch::Klassisch {
            eprintln!(
                "WARNUNG: Datenbank nur klassisch verbunden (Rückfall Nr. {})",
                verbindung::rueckfaelle()
            );
        }
        return Ok(c);
    }
    let cfg: Config = url.parse().map_err(|e| format!("Datenbankadresse: {e}"))?;
    let nur_socket =
        !cfg.get_hosts().is_empty() && cfg.get_hosts().iter().all(|h| matches!(h, Host::Unix(_)));
    if !nur_socket {
        return Err("Netzverbindung zur Datenbank nur mit TLS: PPC_DATABASE_CA setzen".into());
    }
    cfg.connect(NoTls).map_err(|e| format!("Datenbank: {e}"))
}
