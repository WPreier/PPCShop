//! Der Signierdienst als Netzdienst (Signier-VM, ShopPlan Kap. 06).
//!
//! * `GET  /v1/gesund` – ohne Anmeldung, nur Version
//! * `GET  /v1/schluessel` – öffentliche Schlüssel aller Zwecke des Clients
//! * `POST /v1/journal-siegel` – Siegelkörper (JSON) → signiertes Siegel (JSON)
//!
//! Jede Anfrage außer `gesund` muss nach [`crate::protokoll`] signiert sein,
//! und der Client muss den Zweck dürfen. Antworten: 200, 400 (Form), 401
//! (Anmeldung, Zeit, Nonce), 403 (Zweck), 409 (Siegel abgelehnt, z. B. kein
//! Anschluss), 413 (zu groß), 404.
//!
//! Läuft einfädig: Siegel werden der Reihe nach signiert, das schützt den
//! Anschluss an das letzte Siegel ohne weitere Sperre.

use std::collections::HashMap;
use std::io::Read;

use ppc_siegel::{Siegelkoerper, Zweck};
use serde::{Deserialize, Serialize};
use tiny_http::{Header, Method, Request, Response, Server};

use crate::Signierer;
use crate::protokoll::{
    GEHEIMNIS_MIN, KOPF_CLIENT, KOPF_NONCE, KOPF_SIGNATUR, KOPF_ZEIT, ZEITFENSTER, hmac_pruefen,
    nonce_gueltig, signierzeile,
};

/// Größte Anfrage in Bytes.
const KOERPER_MAX: u64 = 64 * 1024;

/// Ein Client in `clients.json`.
#[derive(Clone, Serialize, Deserialize)]
pub struct Client {
    pub id: String,
    /// Geheimnis (hex, mindestens 32 Bytes).
    pub geheimnis_hex: String,
    pub zwecke: Vec<Zweck>,
}

impl std::fmt::Debug for Client {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Client")
            .field("id", &self.id)
            .field("zwecke", &self.zwecke)
            .finish_non_exhaustive()
    }
}

/// Inhalt von `clients.json`.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Clients {
    pub clients: Vec<Client>,
}

/// Zustand des Dienstes.
#[derive(Debug)]
pub struct Dienst {
    signierer: HashMap<Zweck, Signierer>,
    clients: HashMap<String, (Vec<u8>, Vec<Zweck>)>,
    /// Gesehene Nonces mit Zeit, je Client; älter als das Zeitfenster wird verworfen.
    nonces: HashMap<(String, String), i64>,
}

/// Fehlerantwort.
#[derive(Debug, Serialize)]
struct Fehler<'a> {
    fehler: &'a str,
}

impl Dienst {
    pub fn neu(signierer: Vec<Signierer>, clients: Clients) -> Result<Self, String> {
        let mut c = HashMap::new();
        for k in clients.clients {
            let g = hex::decode(&k.geheimnis_hex)
                .map_err(|_| format!("{}: Geheimnis nicht hex", k.id))?;
            if g.len() < GEHEIMNIS_MIN {
                return Err(format!(
                    "{}: Geheimnis kürzer als {GEHEIMNIS_MIN} Bytes",
                    k.id
                ));
            }
            c.insert(k.id, (g, k.zwecke));
        }
        Ok(Self {
            signierer: signierer.into_iter().map(|s| (s.zweck(), s)).collect(),
            clients: c,
            nonces: HashMap::new(),
        })
    }

    /// Bearbeitet eine Anfrage; reine Funktion für Tests ohne Netz.
    /// Antwort: (Status, JSON-Körper).
    pub fn bearbeiten(
        &mut self,
        methode: &str,
        pfad: &str,
        kopf: &dyn Fn(&str) -> Option<String>,
        koerper: &[u8],
        jetzt: i64,
    ) -> (u16, String) {
        let fehler = |s: u16, t: &str| {
            (
                s,
                serde_json::to_string(&Fehler { fehler: t }).unwrap_or_default(),
            )
        };
        if methode == "GET" && pfad == "/v1/gesund" {
            return (
                200,
                format!(
                    r#"{{"dienst":"ppc-signer","version":"{}"}}"#,
                    env!("CARGO_PKG_VERSION")
                ),
            );
        }
        // Anmeldung
        let (Some(client), Some(zeit), Some(nonce), Some(sig)) = (
            kopf(KOPF_CLIENT),
            kopf(KOPF_ZEIT),
            kopf(KOPF_NONCE),
            kopf(KOPF_SIGNATUR),
        ) else {
            return fehler(401, "Anmeldung fehlt");
        };
        let Some((geheimnis, zwecke)) = self.clients.get(&client) else {
            return fehler(401, "Anmeldung ungültig");
        };
        let Ok(zeit) = zeit.parse::<i64>() else {
            return fehler(401, "Zeit ungültig");
        };
        if (zeit - jetzt).abs() > ZEITFENSTER {
            return fehler(401, "Zeit außerhalb des Fensters");
        }
        if !nonce_gueltig(&nonce) {
            return fehler(401, "Nonce ungültig");
        }
        let zeile = signierzeile(methode, pfad, &client, zeit, &nonce, koerper);
        if !hmac_pruefen(geheimnis, &zeile, &sig) {
            return fehler(401, "Anmeldung ungültig");
        }
        self.nonces.retain(|_, t| (jetzt - *t).abs() <= ZEITFENSTER);
        if self.nonces.insert((client.clone(), nonce), jetzt).is_some() {
            return fehler(401, "Nonce schon verwendet");
        }
        let zwecke = zwecke.clone();
        match (methode, pfad) {
            ("GET", "/v1/schluessel") => {
                let liste: Vec<_> = zwecke
                    .iter()
                    .filter_map(|z| self.signierer.get(z))
                    .filter_map(|s| s.oeffentlich().ok())
                    .collect();
                (200, serde_json::to_string(&liste).unwrap_or_default())
            }
            ("POST", "/v1/journal-siegel") => {
                if !zwecke.contains(&Zweck::Journal) {
                    return fehler(403, "Zweck journal nicht erlaubt");
                }
                let Some(s) = self.signierer.get(&Zweck::Journal) else {
                    return fehler(403, "kein Schlüssel für journal");
                };
                let k: Siegelkoerper = match serde_json::from_slice(koerper) {
                    Ok(k) => k,
                    Err(e) => return fehler(400, &e.to_string()),
                };
                match s.siegel_signieren(&k) {
                    Ok(siegel) => (200, serde_json::to_string(&siegel).unwrap_or_default()),
                    Err(crate::Ablehnung::Speicher(e)) => fehler(500, &e),
                    Err(e) => fehler(409, &e.to_string()),
                }
            }
            _ => fehler(404, "unbekannt"),
        }
    }

    /// Bedient Anfragen auf `adresse` (z. B. `10.0.5.10:7443`), bis der Prozess endet.
    pub fn laufen(self, adresse: &str) -> Result<(), String> {
        let server = Server::http(adresse).map_err(|e| e.to_string())?;
        self.laufen_mit(&server);
        Ok(())
    }

    /// Bedient Anfragen eines schon gebundenen Servers (Tests: Port 0).
    pub fn laufen_mit(mut self, server: &Server) {
        for anfrage in server.incoming_requests() {
            self.eine(anfrage);
        }
    }

    fn eine(&mut self, mut a: Request) {
        let methode = match a.method() {
            Method::Get => "GET",
            Method::Post => "POST",
            _ => "ANDERS",
        };
        let pfad = a.url().to_string();
        let kopf_liste: Vec<(String, String)> = a
            .headers()
            .iter()
            .map(|h| {
                (
                    h.field.as_str().as_str().to_string(),
                    h.value.as_str().to_string(),
                )
            })
            .collect();
        let kopf = |n: &str| {
            kopf_liste
                .iter()
                .find(|(k, _)| k.eq_ignore_ascii_case(n))
                .map(|(_, w)| w.clone())
        };
        let mut koerper = Vec::new();
        let zu_gross = a
            .as_reader()
            .take(KOERPER_MAX + 1)
            .read_to_end(&mut koerper)
            .is_err()
            || koerper.len() as u64 > KOERPER_MAX;
        let (status, text) = if zu_gross {
            (413, r#"{"fehler":"zu groß"}"#.to_string())
        } else {
            self.bearbeiten(
                methode,
                &pfad,
                &kopf,
                &koerper,
                jiff::Timestamp::now().as_second(),
            )
        };
        let mut r = Response::from_string(text).with_status_code(status);
        if let Ok(h) = Header::from_bytes(&b"Content-Type"[..], &b"application/json"[..]) {
            r = r.with_header(h);
        }
        let _ = a.respond(r);
    }
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used)]
    use super::*;
    use crate::protokoll::hmac_hex;

    fn dienst(ordner: &std::path::Path) -> Dienst {
        let paar = ppc_siegel::Schluesselpaar::erzeugen("j-1", Zweck::Journal).unwrap();
        let s = Signierer::neu(paar, ordner).unwrap();
        Dienst::neu(
            vec![s],
            Clients {
                clients: vec![
                    Client {
                        id: "ledger".into(),
                        geheimnis_hex: "11".repeat(32),
                        zwecke: vec![Zweck::Journal],
                    },
                    Client {
                        id: "web".into(),
                        geheimnis_hex: "22".repeat(32),
                        zwecke: vec![Zweck::Seitenmanifest],
                    },
                ],
            },
        )
        .unwrap()
    }

    fn senden(
        d: &mut Dienst,
        client: &str,
        geheimnis: u8,
        zeit: i64,
        nonce: &str,
        jetzt: i64,
    ) -> u16 {
        let zeile = signierzeile("GET", "/v1/schluessel", client, zeit, nonce, b"");
        let sig = hmac_hex(&[geheimnis; 32], &zeile);
        let k = [
            (KOPF_CLIENT, client.to_string()),
            (KOPF_ZEIT, zeit.to_string()),
            (KOPF_NONCE, nonce.to_string()),
            (KOPF_SIGNATUR, sig),
        ];
        let kopf = |n: &str| k.iter().find(|(a, _)| *a == n).map(|(_, w)| w.clone());
        d.bearbeiten("GET", "/v1/schluessel", &kopf, b"", jetzt).0
    }

    #[test]
    fn anmeldung_zeit_nonce_zweck() {
        let o = std::env::temp_dir().join(format!("ppc-dienst-{}", std::process::id()));
        let mut d = dienst(&o);
        let n1 = "a".repeat(32);
        assert_eq!(senden(&mut d, "ledger", 0x11, 1000, &n1, 1000), 200);
        // Wiederholung derselben Nonce, falsches Geheimnis, Zeit außerhalb, unbekannter Client.
        assert_eq!(senden(&mut d, "ledger", 0x11, 1000, &n1, 1001), 401);
        assert_eq!(
            senden(&mut d, "ledger", 0x12, 1000, &"b".repeat(32), 1000),
            401
        );
        assert_eq!(
            senden(&mut d, "ledger", 0x11, 1000, &"c".repeat(32), 1121),
            401
        );
        assert_eq!(
            senden(&mut d, "fremd", 0x11, 1000, &"d".repeat(32), 1000),
            401
        );
        assert_eq!(senden(&mut d, "ledger", 0x11, 1000, "kurz", 1000), 401);
        // Ohne Köpfe: 401; gesund ohne Anmeldung: 200.
        assert_eq!(
            d.bearbeiten("GET", "/v1/schluessel", &|_| None, b"", 1000)
                .0,
            401
        );
        assert_eq!(
            d.bearbeiten("GET", "/v1/gesund", &|_| None, b"", 1000).0,
            200
        );
        // Client ohne Zweck journal darf nicht siegeln.
        let zeile = signierzeile(
            "POST",
            "/v1/journal-siegel",
            "web",
            1000,
            &"e".repeat(32),
            b"{}",
        );
        let k = [
            (KOPF_CLIENT, "web".to_string()),
            (KOPF_ZEIT, "1000".to_string()),
            (KOPF_NONCE, "e".repeat(32)),
            (KOPF_SIGNATUR, hmac_hex(&[0x22; 32], &zeile)),
        ];
        let kopf = |n: &str| k.iter().find(|(a, _)| *a == n).map(|(_, w)| w.clone());
        assert_eq!(
            d.bearbeiten("POST", "/v1/journal-siegel", &kopf, b"{}", 1000)
                .0,
            403
        );
        let _ = std::fs::remove_dir_all(o);
    }

    #[test]
    fn kurzes_geheimnis_wird_abgelehnt() {
        let r = Dienst::neu(
            vec![],
            Clients {
                clients: vec![Client {
                    id: "x".into(),
                    geheimnis_hex: "11".repeat(16),
                    zwecke: vec![],
                }],
            },
        );
        assert!(r.is_err());
    }
}
