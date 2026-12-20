// Co-author: OpenAI Codex
//! Reverse direction of SD-04: CRADiPa fetches the catalog of the shop at night, `GET
//! /api/v1/compliance/katalog`So that no push is lost.
//!
//! [`Pruefer`] examines the notification according to HMAC v1 (heads such as SD-01, protocol
//! [`crate::PROTOKOLL`]). It is independent of the HTTP server and serves as a reference for
//! testing in `cradipa-edge` (CR-01) same rules, same error codes.

use std::collections::HashMap;

use ppc_signer::protokoll::{
    GEHEIMNIS_MIN, KOPF_CLIENT, KOPF_NONCE, KOPF_SIGNATUR, KOPF_ZEIT, ZEITFENSTER, hmac_pruefen,
    nonce_gueltig, signierzeile_fuer,
};
use serde::Serialize;
use sha2::{Digest, Sha256};

use crate::cce::{CCE_VERSION, Umschlag};

/// Path of the catalog API in the shop.
pub const PFAD: &str = "/api/v1/compliance/katalog";

/// Checks registered requests (HMAC v1) and remembers Nonces.
pub struct Pruefer {
    protokoll: String,
    clients: HashMap<String, Vec<u8>>,
    nonces: HashMap<(String, String), i64>,
}

impl std::fmt::Debug for Pruefer {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Pruefer")
            .field("protokoll", &self.protokoll)
            .field("clients", &self.clients.keys().collect::<Vec<_>>())
            .finish_non_exhaustive()
    }
}

/// Rejected login: HTTP status and reason (without secrets).
pub type Ablehnung = (u16, &'static str);

impl Pruefer {
    /// `clients`: ID → secret (at least 32 bytes).
    pub fn neu(protokoll: &str, clients: Vec<(String, Vec<u8>)>) -> Result<Self, String> {
        let mut c = HashMap::new();
        for (id, g) in clients {
            if g.len() < GEHEIMNIS_MIN {
                return Err(format!("{id}: Geheimnis kürzer als {GEHEIMNIS_MIN} Bytes"));
            }
            c.insert(id, g);
        }
        Ok(Self {
            protokoll: protokoll.into(),
            clients: c,
            nonces: HashMap::new(),
        })
    }

    /// Checks a request; `pfad` with query part just like sent. Result: Client identifier.
    pub fn pruefen(
        &mut self,
        methode: &str,
        pfad: &str,
        kopf: &dyn Fn(&str) -> Option<String>,
        koerper: &[u8],
        jetzt: i64,
    ) -> Result<String, Ablehnung> {
        let (Some(client), Some(zeit), Some(nonce), Some(sig)) = (
            kopf(KOPF_CLIENT),
            kopf(KOPF_ZEIT),
            kopf(KOPF_NONCE),
            kopf(KOPF_SIGNATUR),
        ) else {
            return Err((401, "Anmeldung fehlt"));
        };
        let Some(geheimnis) = self.clients.get(&client) else {
            return Err((401, "Anmeldung ungültig"));
        };
        let Ok(zeit) = zeit.parse::<i64>() else {
            return Err((401, "Zeit ungültig"));
        };
        if (zeit - jetzt).abs() > ZEITFENSTER {
            return Err((401, "Zeit außerhalb des Fensters"));
        }
        if !nonce_gueltig(&nonce) {
            return Err((401, "Nonce ungültig"));
        }
        let zeile = signierzeile_fuer(
            &self.protokoll,
            methode,
            pfad,
            &client,
            zeit,
            &nonce,
            koerper,
        );
        if !hmac_pruefen(geheimnis, &zeile, &sig) {
            return Err((401, "Anmeldung ungültig"));
        }
        self.nonces.retain(|_, t| (jetzt - *t).abs() <= ZEITFENSTER);
        if self.nonces.insert((client.clone(), nonce), jetzt).is_some() {
            return Err((401, "Nonce schon verwendet"));
        }
        Ok(client)
    }
}

#[derive(Serialize)]
struct Katalog<'a> {
    envelope_version: &'a str,
    etag: &'a str,
    count: usize,
    products: Vec<&'a Umschlag>,
}

/// `etag` of the catalogue: SHA-256 via the CCE hashes of all envelopes, sorted by GTIN, per line
/// `gtin:hash\n`.
pub fn etag(umschlaege: &[Umschlag]) -> Result<String, String> {
    let mut v: Vec<&Umschlag> = umschlaege.iter().collect();
    v.sort_by(|a, b| a.product_identity.gtin.cmp(&b.product_identity.gtin));
    let mut h = Sha256::new();
    for u in v {
        h.update(format!("{}:{}\n", u.product_identity.gtin, u.hash_hex()?).as_bytes());
    }
    Ok(hex::encode(h.finalize()))
}

/// Edited `GET /api/v1/compliance/katalog`. Answer: status, body, `ETag`. Mit `If-None-Match` equal
/// to the current `etag` 304 comes without body.
pub fn bearbeiten(
    pruefer: &mut Pruefer,
    methode: &str,
    pfad: &str,
    kopf: &dyn Fn(&str) -> Option<String>,
    jetzt: i64,
    umschlaege: &[Umschlag],
) -> (u16, String, Option<String>) {
    let fehler = |s: u16, t: &str| (s, serde_json::json!({ "fehler": t }).to_string(), None);
    if let Err((s, t)) = pruefer.pruefen(methode, pfad, kopf, b"", jetzt) {
        return fehler(s, t);
    }
    if methode != "GET" || pfad != PFAD {
        return fehler(404, "unbekannt");
    }
    let tag = match etag(umschlaege) {
        Ok(t) => t,
        Err(e) => return fehler(500, &e),
    };
    if kopf("If-None-Match").is_some_and(|w| w.trim_matches('"') == tag) {
        return (304, String::new(), Some(tag));
    }
    let k = Katalog {
        envelope_version: CCE_VERSION,
        etag: &tag,
        count: umschlaege.len(),
        products: umschlaege.iter().collect(),
    };
    match serde_json::to_string(&k) {
        Ok(b) => (200, b, Some(tag)),
        Err(e) => fehler(500, &e.to_string()),
    }
}
