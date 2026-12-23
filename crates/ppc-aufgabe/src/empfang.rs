//! Receives the signed notifications of the IT ticket system (ShopPlan Ch. 11, contract
//! `docs/schnittstellen/ticketsystem.md`).
//!
//! The receiver faces the internet (behind sedat) and therefore runs as its own process with the
//! database role `ppc_ticket`. It stores each notification once and marks the ticket. What follows
//! from it is decided by [`crate::ticket::senden`], which reads the current state itself.

use jiff::{SignedDuration, Timestamp};
use ppc_db::postgres::Client;
use ppc_signer::protokoll::hmac_pruefen;
use serde::Deserialize;
use serde_json::Value;

use crate::db;
use crate::ticket::{KOPF_NONCE, KOPF_SIGNATUR, KOPF_ZEIT, signierzeile};

pub const PFAD: &str = "/hooks/tickets";
/// Largest body in bytes.
pub const KOERPER_MAX: u64 = 64 * 1024;
/// Allowed clock deviation in seconds.
pub const ZEITFENSTER: i64 = 300;
const NONCE_H: i64 = 24;

#[derive(Deserialize)]
struct Umschlag {
    id: String,
    event: String,
    daten: Value,
}

/// Checks the signature, without the database. `Ok` contains the nonce.
fn anmeldung(
    geheimnis: &[u8],
    kopf: &dyn Fn(&str) -> Option<String>,
    koerper: &[u8],
    jetzt: Timestamp,
) -> Option<String> {
    let zeit = kopf(KOPF_ZEIT)?;
    let nonce = kopf(KOPF_NONCE)?;
    let sig = kopf(KOPF_SIGNATUR)?;
    let abstand = zeit.parse::<i64>().ok()?.checked_sub(jetzt.as_second())?;
    let nonce_gut = (16..=128).contains(&nonce.len())
        && nonce
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'_' | b'-'));
    if !nonce_gut || !(-ZEITFENSTER..=ZEITFENSTER).contains(&abstand) {
        return None;
    }
    let zeile = signierzeile("POST", PFAD, &zeit, &nonce, koerper);
    hmac_pruefen(geheimnis, &zeile, &sig).then_some(nonce)
}

/// Handles one request and returns the HTTP status. `verbinden` is called only after the signature
/// was found valid. 204 is returned only after the notification is stored for good; any other
/// status makes the ticket system repeat it.
pub fn annehmen(
    verbinden: impl FnOnce() -> Result<Client, String>,
    geheimnis: &[u8],
    methode: &str,
    pfad: &str,
    kopf: &dyn Fn(&str) -> Option<String>,
    koerper: &[u8],
    jetzt: Timestamp,
) -> Result<u16, String> {
    if pfad != PFAD {
        return Ok(404);
    }
    if methode != "POST" {
        return Ok(405);
    }
    let Some(nonce) = anmeldung(geheimnis, kopf, koerper, jetzt) else {
        return Ok(401);
    };
    let laenge = |s: &str, max: usize| (1..=max).contains(&s.chars().count());
    let Some((u, shop_ref)) = serde_json::from_slice::<Umschlag>(koerper)
        .ok()
        .and_then(|u| {
            let r = u.daten.get("shop_ref")?.as_str()?.to_string();
            // PostgreSQL cannot store U+0000 in jsonb.
            let speicherbar = !u.daten.to_string().contains("\\u0000");
            (speicherbar
                && laenge(&u.id, 128)
                && laenge(&u.event, 64)
                && laenge(&r, 64)
                && ![&u.id, &u.event, &r].iter().any(|s| s.contains('\0')))
            .then_some((u, r))
        })
    else {
        return Ok(400);
    };
    let mut c = verbinden()?;
    let mut tx = c.transaction().map_err(db)?;
    tx.execute(
        "DELETE FROM aufgabe.ticket_nonce WHERE gesehen < $1",
        &[&(jetzt - SignedDuration::from_hours(NONCE_H))],
    )
    .map_err(db)?;
    let neu = tx
        .execute(
            "INSERT INTO aufgabe.ticket_nonce (nonce, gesehen) VALUES ($1, $2) ON CONFLICT DO NOTHING",
            &[&nonce, &jetzt],
        )
        .map_err(db)?;
    if neu == 0 {
        return Ok(409);
    }
    let neu = tx
        .execute(
            "INSERT INTO aufgabe.ticket_meldung (id, event, shop_ref, daten, empfangen)
             VALUES ($1, $2, $3, $4, $5) ON CONFLICT DO NOTHING",
            &[&u.id, &u.event, &shop_ref, &u.daten, &jetzt],
        )
        .map_err(db)?;
    if neu == 1 {
        tx.execute(
            "UPDATE aufgabe.ticket SET pruefen = true WHERE shop_ref = $1",
            &[&shop_ref],
        )
        .map_err(db)?;
    }
    tx.commit().map_err(db)?;
    Ok(204)
}
