//! `ppc-admin` – Admin-API (nur Büronetz).
//!
//! ```text
//! PPC_DATABASE_URL=… ppc-admin dienst
//! PPC_DATABASE_URL=… ppc-admin einrichten <konto> <name>
//! ppc-admin --version
//! ```
//!
//! Umgebung des Dienstes:
//!
//! | Variable | Vorgabe | Bedeutung |
//! |---|---|---|
//! | `PPC_ADMIN_ADRESSE` | `127.0.0.1:8095` | Adresse und Port |
//! | `PPC_ADMIN_RP_ID` | `admin.ppcshop.online` | WebAuthn-RP-ID |
//! | `PPC_ADMIN_ORIGINS` | `https://admin.ppcshop.online` | zulässige Origins, mit Komma |
//! | `PPC_ADMIN_NETZE` | `127.0.0.1/32,::1/128` | Büronetz (O-30), CIDR mit Komma |
//! | `PPC_ADMIN_CLIENTS` | – | JSON-Datei mit Maschinen-Clients (Protokoll v1, nur lesen) |
//!
//! Datenbank wie `ppc-core` (Rolle `ppc_core`, TLS über `PPC_DATABASE_CA`).

use std::process::ExitCode;

use ppc_admin::dienst::{self, Dienst, Einstellung, MaschinenDatei};
use ppc_admin::netz::Netz;
use ppc_admin::webauthn::Partei;
use ppc_uhr::{SystemUhr, Uhr};

fn umgebung(n: &str, vorgabe: &str) -> String {
    std::env::var(n).unwrap_or_else(|_| vorgabe.to_string())
}

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().collect();
    match args.get(1).map(String::as_str) {
        Some("--version") => {
            println!("ppc-admin {}", env!("CARGO_PKG_VERSION"));
            ExitCode::SUCCESS
        }
        Some("dienst") => match laufen() {
            Ok(()) => ExitCode::SUCCESS,
            Err(e) => {
                eprintln!("FEHLER: {e}");
                ExitCode::FAILURE
            }
        },
        Some("einrichten") if args.len() == 4 => {
            let r = datenbank().and_then(|mut c| {
                dienst::einrichten(&mut c, &args[2], &args[3], SystemUhr.jetzt())
            });
            match r {
                Ok(code) => {
                    println!(
                        "Konto {} angelegt. Einrichtungscode (24 h, einmal):",
                        args[2]
                    );
                    println!("{code}");
                    ExitCode::SUCCESS
                }
                Err(e) => {
                    eprintln!("FEHLER: {e}");
                    ExitCode::FAILURE
                }
            }
        }
        _ => {
            eprintln!("Aufruf: ppc-admin dienst | einrichten <konto> <name> | --version");
            ExitCode::from(2)
        }
    }
}

fn datenbank() -> Result<postgres::Client, String> {
    let url =
        std::env::var("PPC_DATABASE_URL").map_err(|_| "PPC_DATABASE_URL fehlt".to_string())?;
    ppc_db::verbindung::verbinden_aus_umgebung(&url)
}

fn laufen() -> Result<(), String> {
    let netze = Netz::liste(&umgebung("PPC_ADMIN_NETZE", "127.0.0.1/32,::1/128"))?;
    let maschinen = match std::env::var("PPC_ADMIN_CLIENTS") {
        Ok(p) => {
            let t = std::fs::read(&p).map_err(|e| format!("{p}: {e}"))?;
            serde_json::from_slice::<MaschinenDatei>(&t)
                .map_err(|e| format!("{p}: {e}"))?
                .maschinen()?
        }
        Err(_) => Vec::new(),
    };
    let e = Einstellung {
        partei: Partei {
            rp_id: umgebung("PPC_ADMIN_RP_ID", "admin.ppcshop.online"),
            origins: umgebung("PPC_ADMIN_ORIGINS", "https://admin.ppcshop.online")
                .split(',')
                .map(|s| s.trim().to_string())
                .filter(|s| !s.is_empty())
                .collect(),
        },
        netze,
        maschinen,
    };
    let mut c = datenbank()?;
    let adresse = umgebung("PPC_ADMIN_ADRESSE", "127.0.0.1:8095");
    let server = tiny_http::Server::http(&adresse).map_err(|e| e.to_string())?;
    eprintln!("ppc-admin {} auf {adresse}", env!("CARGO_PKG_VERSION"));
    Dienst::neu(e, Box::new(SystemUhr)).laufen(&mut c, &server);
    Ok(())
}
