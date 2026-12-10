//! Gegenrichtung von SD-04: CRADiPa holt nachts den Katalog des Shops,
//! `GET /api/v1/compliance/katalog`, damit kein Push verloren geht.
//!
//! [`Pruefer`] prüft die Anmeldung nach HMAC v1 (Köpfe wie SD-01, Protokoll
//! [`crate::PROTOKOLL`]). Er ist unabhängig vom HTTP-Server und dient zugleich
//! als Referenz für die Prüfung in `cradipa-edge` (Befund CR-01): dieselben
//! Regeln, dieselben Fehlercodes.

use std::collections::HashMap;

use ppc_signer::protokoll::{
    GEHEIMNIS_MIN, KOPF_CLIENT, KOPF_NONCE, KOPF_SIGNATUR, KOPF_ZEIT, ZEITFENSTER, hmac_pruefen,
    nonce_gueltig, signierzeile_fuer,
};
use serde::Serialize;
use sha2::{Digest, Sha256};

use crate::cce::{CCE_VERSION, Umschlag};

/// Pfad der Katalog-API im Shop.
pub const PFAD: &str = "/api/v1/compliance/katalog";

/// Prüft angemeldete Anfragen (HMAC v1) und merkt sich Nonces.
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

/// Abgelehnte Anmeldung: HTTP-Status und Grund (ohne Geheimnisse).
pub type Ablehnung = (u16, &'static str);

impl Pruefer {
    /// `clients`: Kennung → Geheimnis (mindestens 32 Bytes).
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

    /// Prüft eine Anfrage; `pfad` mit Abfrageteil genau wie gesendet.
    /// Ergebnis: Kennung des Clients.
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

/// `etag` des Katalogs: SHA-256 über die CCE-Hashes aller Umschläge,
/// nach GTIN sortiert, je Zeile `gtin:hash\n`.
pub fn etag(umschlaege: &[Umschlag]) -> Result<String, String> {
    let mut v: Vec<&Umschlag> = umschlaege.iter().collect();
    v.sort_by(|a, b| a.product_identity.gtin.cmp(&b.product_identity.gtin));
    let mut h = Sha256::new();
    for u in v {
        h.update(format!("{}:{}\n", u.product_identity.gtin, u.hash_hex()?).as_bytes());
    }
    Ok(hex::encode(h.finalize()))
}

/// Bearbeitet `GET /api/v1/compliance/katalog`. Antwort: Status, Körper,
/// `ETag`. Mit `If-None-Match` gleich dem aktuellen `etag` kommt 304 ohne Körper.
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
