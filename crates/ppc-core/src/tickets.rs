//! Commands for the IT ticket system (ShopPlan Ch. 11 and 48 §2.3).
//!
//! | Variable | Purpose |
//! |---|---|
//! | `PPC_TICKET_URL` | Address of the ticket system without path, `https://…` |
//! | `PPC_TICKET_GEHEIMNIS` | File with the key shop → ticket system (at least 32 characters) |
//! | `PPC_TICKET_KUNDE` | Customer number under which the ticket system keeps the shop |
//! | `PPC_TICKET_ADMIN_URL` | optional: start of the admin page for the link in the ticket |
//! | `PPC_TICKET_CA` | optional: own root certificate (PEM) |
//! | `PPC_TICKET_WEBHOOK_GEHEIMNIS` | File with the second key, ticket system → shop |
//! | `PPC_TICKET_ADRESSE` | Listen address of the receiver, default `127.0.0.1:8097` |

use std::io::Read;
use std::process::ExitCode;

use ppc_aufgabe::empfang;
use ppc_aufgabe::ticket::{self, Anzeige, Api, Einstellung};
use ppc_db::verbindung;

fn umgebung(n: &str) -> Result<String, String> {
    std::env::var(n).map_err(|_| format!("{n} fehlt"))
}

fn datei(n: &str) -> Result<Vec<u8>, String> {
    let pfad = umgebung(n)?;
    std::fs::read(&pfad).map_err(|e| format!("{pfad}: {e}"))
}

fn geheimnis(n: &str) -> Result<Vec<u8>, String> {
    let g = datei(n)?.trim_ascii().to_vec();
    if g.len() < 32 {
        return Err(format!("{n}: mindestens 32 Zeichen nötig"));
    }
    Ok(g)
}

fn api() -> Result<Api, String> {
    let ca = std::env::var_os("PPC_TICKET_CA")
        .map(|_| datei("PPC_TICKET_CA"))
        .transpose()?;
    Api::neu(
        &umgebung("PPC_TICKET_URL")?,
        geheimnis("PPC_TICKET_GEHEIMNIS")?,
        ca,
    )
}

fn ausgang(r: Result<String, String>) -> ExitCode {
    match r {
        Ok(t) => {
            println!("{}", ppc_sprache::text(t));
            ExitCode::SUCCESS
        }
        Err(e) => {
            eprintln!("{}", ppc_sprache::text(e));
            ExitCode::FAILURE
        }
    }
}

pub fn pruefen() -> ExitCode {
    ausgang(api().and_then(|a| {
        a.gesund().map_err(|e| e.to_string())?;
        Ok("Ticketsystem erreichbar, Signatur angenommen".into())
    }))
}

/// One run (systemd timer, every minute). Exit code 1 if a ticket could not be transferred.
pub fn senden(c: &mut ppc_db::postgres::Client) -> ExitCode {
    let r = (|| {
        let e = Einstellung::neu(
            &umgebung("PPC_TICKET_KUNDE")?,
            std::env::var("PPC_TICKET_ADMIN_URL").ok().as_deref(),
        )?;
        ticket::senden(c, &api()?, &e, jiff::Timestamp::now())
    })();
    match r {
        Ok(b) => {
            println!("{}", ppc_sprache::text(&b));
            for f in &b.fehler {
                eprintln!("{}", ppc_sprache::text(f));
            }
            if b.fehler.is_empty() {
                ExitCode::SUCCESS
            } else {
                ExitCode::FAILURE
            }
        }
        Err(e) => ausgang(Err(e)),
    }
}

/// Ticket part of a line of `offene-punkte`.
pub fn zusatz(t: &Anzeige) -> String {
    let mut s = match (&t.it_ticket_id, &t.link) {
        (Some(id), Some(l)) => format!(" | IT-Ticket {id} ({}) {l}", t.status),
        (Some(id), None) => format!(" | IT-Ticket {id} ({})", t.status),
        (None, _) => " | IT-Ticket ausstehend".into(),
    };
    if let Some(f) = &t.fehler {
        s.push_str(&format!(" | {f}"));
    }
    if let Some(r) = &t.rueckfrage {
        // One line per point: the text comes from outside.
        let r: String = r
            .chars()
            .map(|z| if z.is_control() { ' ' } else { z })
            .take(300)
            .collect();
        s.push_str(&format!(" | Rückfrage: {r}"));
    }
    s
}

/// Receiver of the notifications, only on this computer; sedat passes `/hooks/tickets` on.
/// Database role `ppc_ticket`.
pub fn empfangen() -> ExitCode {
    let vorbereitet = (|| {
        let url = umgebung("PPC_DATABASE_URL")?;
        let g = geheimnis("PPC_TICKET_WEBHOOK_GEHEIMNIS")?;
        // Same key in both directions: a leaked key would open both.
        if std::env::var_os("PPC_TICKET_GEHEIMNIS").is_some()
            && geheimnis("PPC_TICKET_GEHEIMNIS")? == g
        {
            return Err("beide Ticket-Schlüssel müssen verschieden sein".to_string());
        }
        let adresse =
            std::env::var("PPC_TICKET_ADRESSE").unwrap_or_else(|_| "127.0.0.1:8097".into());
        let server = tiny_http::Server::http(&adresse).map_err(|e| e.to_string())?;
        Ok((url, g, adresse, server))
    })();
    let (url, g, adresse, server) = match vorbereitet {
        Ok(v) => v,
        Err(e) => return ausgang(Err(e)),
    };
    eprintln!(
        "{}",
        ppc_sprache::text(format!("Empfang der Ticketmeldungen auf {adresse}"))
    );
    for mut a in server.incoming_requests() {
        let status = eine(&mut a, &url, &g);
        let _ = a.respond(tiny_http::Response::empty(status));
    }
    ExitCode::FAILURE
}

fn eine(a: &mut tiny_http::Request, url: &str, g: &[u8]) -> u16 {
    let methode = a.method().to_string();
    let pfad = a.url().to_string();
    let kopf: Vec<(String, String)> = a
        .headers()
        .iter()
        .map(|h| (h.field.to_string(), h.value.to_string()))
        .collect();
    let mut k = Vec::new();
    if pfad == empfang::PFAD {
        let gelesen = a
            .as_reader()
            .take(empfang::KOERPER_MAX + 1)
            .read_to_end(&mut k);
        if gelesen.is_err() {
            return 400;
        }
        if k.len() as u64 > empfang::KOERPER_MAX {
            return 413;
        }
    }
    let r = empfang::annehmen(
        || verbindung::verbinden_aus_umgebung(url),
        g,
        &methode,
        &pfad,
        &|n| {
            // A header sent twice is ambiguous and counts as missing.
            let mut treffer = kopf.iter().filter(|(f, _)| f.eq_ignore_ascii_case(n));
            let (_, w) = treffer.next()?;
            treffer.next().is_none().then(|| w.clone())
        },
        &k,
        jiff::Timestamp::now(),
    );
    r.unwrap_or_else(|e| {
        eprintln!("{}", ppc_sprache::text(e));
        503
    })
}
