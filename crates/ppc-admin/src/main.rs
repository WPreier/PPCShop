// Co-author: OpenAI Codex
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
//! | `PPC_ADMIN_RP_ID` | `admin.ppcshop.at` | WebAuthn-RP-ID |
//! | `PPC_ADMIN_ORIGINS` | `https://admin.ppcshop.at` | Allowed origins, comma-separated |
//! | `PPC_ADMIN_NETZE` | `127.0.0.1/32,::1/128` | Office networks, comma-separated CIDR |
//! | `PPC_ADMIN_CLIENTS` | – | Read-only machine clients (JSON, protocol v1) |
//!
//! Database such as `ppc-core` (Role `ppc_core`, TLS over `PPC_DATABASE_CA`).

mod portal;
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
        Some("portal") => portal::run(),
        Some("--version") => {
            println!("ppc-admin {}", env!("CARGO_PKG_VERSION"));
            ExitCode::SUCCESS
        }
        Some("serve" | "dienst") => match laufen() {
            Ok(()) => ExitCode::SUCCESS,
            Err(e) => {
                eprintln!("ERROR: {}", ppc_sprache::text(e));
                ExitCode::FAILURE
            }
        },
        Some("bootstrap") if args.len() == 4 && interactive_console() => {
            eprintln!("Type the account ID to confirm bootstrap:");
            let mut answer = String::new();
            if std::io::stdin().read_line(&mut answer).is_err()
                || answer.trim() != args[2]
                || !interactive_console()
            {
                return ExitCode::FAILURE;
            }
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
                    eprintln!("ERROR: {}", ppc_sprache::text(e));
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
            rp_id: umgebung("PPC_ADMIN_RP_ID", "admin.ppcshop.at"),
            origins: umgebung("PPC_ADMIN_ORIGINS", "https://admin.ppcshop.at")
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
    eprintln!(
        "{}",
        ppc_sprache::text(format!(
            "ppc-admin {} auf {adresse}",
            env!("CARGO_PKG_VERSION")
        ))
    );
    Dienst::neu(e, Box::new(SystemUhr)).laufen(&mut c, &server);
    Ok(())
}

// Co-author: OpenAI Codex. The controlling terminal and foreground process group
// come from the kernel. SSH environment variables alone cannot prove interactivity.
#[cfg(target_os = "linux")]
fn interactive_console() -> bool {
    use std::io::IsTerminal;
    use std::os::unix::fs::MetadataExt;
    if !(std::io::stdin().is_terminal()
        && std::io::stdout().is_terminal()
        && std::io::stderr().is_terminal())
    {
        return false;
    }
    let Ok(stat) = std::fs::read_to_string("/proc/self/stat") else {
        return false;
    };
    let Some((_, tail)) = stat.rsplit_once(')') else {
        return false;
    };
    let fields: Vec<_> = tail.split_whitespace().collect();
    let Some(dev) = fields
        .get(4)
        .and_then(|v| v.parse::<u64>().ok())
        .filter(|v| *v != 0)
    else {
        return false;
    };
    let Some(login) = std::fs::read_to_string("/proc/self/loginuid")
        .ok()
        .and_then(|s| s.trim().parse::<u32>().ok())
    else {
        return false;
    };
    let Some(uid) = std::fs::read_to_string("/proc/self/status")
        .ok()
        .and_then(|s| {
            s.lines()
                .find(|line| line.starts_with("Uid:"))
                .and_then(|line| line.split_whitespace().nth(2)?.parse::<u32>().ok())
        })
    else {
        return false;
    };
    login != u32::MAX
        && (login == 0 || login != uid)
        && fields.get(2) == fields.get(5)
        && (0..3).all(|fd| {
            std::fs::metadata(format!("/proc/self/fd/{fd}")).is_ok_and(|m| m.rdev() == dev)
        })
}

#[cfg(not(target_os = "linux"))]
fn interactive_console() -> bool {
    false
}
