//! `ppc-admin` – Admin API (office network only).
//!
//! ```text
//! PPC_DATABASE_URL=... ppc-admin serve
//! PPC_DATABASE_URL=… ppc-admin bootstrap <account> <name>
//! ppc-admin --version
//! ```
//!
//! Environment of the service:
//!
//! | Variable | Default | Purpose |
//! |---|---|---|
//! | `PPC_ADMIN_ADRESSE` | `127.0.0.1:8095` | Listen address |
//! | `PPC_ADMIN_RP_ID` | `admin.ppcshop.online` | WebAuthn-RP-ID |
//! | `PPC_ADMIN_ORIGINS` | `https://admin.ppcshop.online` | Allowed origins, comma-separated |
//! | `PPC_ADMIN_NETZE` | `127.0.0.1/32,::1/128` | Office networks, comma-separated CIDR |
//! | `PPC_ADMIN_CLIENTS` | – | Read-only machine clients (JSON, protocol v1) |
//!
//! Database such as `ppc-core` (Role `ppc_core`, TLS over `PPC_DATABASE_CA`).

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
        Some("serve" | "dienst") => match laufen() {
            Ok(()) => ExitCode::SUCCESS,
            Err(e) => {
                eprintln!("ERROR: {e}");
                ExitCode::FAILURE
            }
        },
        Some("bootstrap") if args.len() == 4 && local_console() => {
            let r = datenbank().and_then(|mut c| {
                dienst::einrichten(&mut c, &args[2], &args[3], SystemUhr.jetzt())
            });
            match r {
                Ok(code) => {
                    println!(
                        "Account {} created. Single-use enrollment code (24 h):",
                        args[2]
                    );
                    println!("{code}");
                    ExitCode::SUCCESS
                }
                Err(e) => {
                    eprintln!("ERROR: {e}");
                    ExitCode::FAILURE
                }
            }
        }
        _ => {
            eprintln!("Usage: ppc-admin serve | bootstrap <account> <name> | --version");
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

// Co-author: OpenAI Codex. Only a foreground Linux virtual console is eligible.
fn local_console() -> bool {
    let Ok(active) = std::fs::read_to_string("/sys/class/tty/tty0/active") else {
        return false;
    };
    let name = active.trim();
    let Some(n) = name.strip_prefix("tty").and_then(|v| v.parse::<u32>().ok()) else {
        return false;
    };
    let Ok(stat) = std::fs::read_to_string("/proc/self/stat") else {
        return false;
    };
    let tty = stat
        .rsplit_once(')')
        .and_then(|(_, s)| s.split_whitespace().nth(4))
        .and_then(|s| s.parse::<u32>().ok());
    (1..=63).contains(&n)
        && tty == Some(1024 + n)
        && (0..3).all(|fd| {
            std::fs::read_link(format!("/proc/self/fd/{fd}"))
                .is_ok_and(|p| p == std::path::Path::new(&format!("/dev/{name}")))
        })
}
