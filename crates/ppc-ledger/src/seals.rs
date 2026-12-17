//! Co-Autor: OpenAI Codex
//! SD-10: interner PPC-Seals-v1-Adapter. Kein automatischer Versand.
use hmac::{Hmac, Mac};
use ppc_netz::ureq::http::Request;
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use uuid::Uuid;

#[derive(Debug, PartialEq, Eq)]
pub enum Fehler {
    Zugriff,
    Unbekannt,
    Protokoll,
    Transport,
    Spaeter { status: u16, sekunden: Option<u64> },
    Http(u16),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Annahme {
    pub mandant: Uuid,
    pub hash: [u8; 32],
    pub log: String,
    pub index: u64,
}

#[derive(Debug)]
pub struct Ungeprueft(pub Value);

pub trait Siegeldienst {
    fn gesund(&self) -> Result<(), Fehler>;
    fn einreichen(&self, hash: [u8; 32]) -> Result<Annahme, Fehler>;
    fn nachweis(&self, beleg: &Annahme) -> Result<Ungeprueft, Fehler>;
}

#[derive(Debug)]
pub struct Antwort {
    pub status: u16,
    pub retry_after: Option<u64>,
    pub daten: Vec<u8>,
}

/// Transport erhält nur den signierten Request. Keine Weiterleitungen zulassen.
pub trait Transport {
    fn senden(&self, anfrage: Request<Vec<u8>>) -> Result<Antwort, Fehler>;
}

pub struct Client<T> {
    mandant: Uuid,
    geheim: [u8; 32],
    transport: T,
}
impl<T> std::fmt::Debug for Client<T> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Seals").finish_non_exhaustive()
    }
}
impl<T: Transport> Client<T> {
    pub fn neu(mandant: Uuid, geheim: [u8; 32], transport: T) -> Self {
        Self {
            mandant,
            geheim,
            transport,
        }
    }
    fn ruf(&self, pfad: &str, daten: Option<Value>, soll: u16) -> Result<Value, Fehler> {
        let methode = if daten.is_some() { "POST" } else { "GET" };
        let body = daten
            .map(|v| v.to_string().into_bytes())
            .unwrap_or_default();
        let mut req = Request::builder()
            .method(methode)
            .uri(format!("https://seals.ppc.at{pfad}"));
        if pfad != "/v1/gesund" {
            let zeit = jiff::Timestamp::now().as_second();
            let nonce = Uuid::new_v4().simple().to_string();
            let text = format!(
                "{methode}\n{pfad}\n{zeit}\n{nonce}\n{}",
                hex::encode(Sha256::digest(&body))
            );
            let mut mac =
                Hmac::<Sha256>::new_from_slice(&self.geheim).map_err(|_| Fehler::Zugriff)?;
            mac.update(text.as_bytes());
            req = req
                .header("PPC-Client", self.mandant.to_string())
                .header("PPC-Zeit", zeit.to_string())
                .header("PPC-Nonce", nonce)
                .header("PPC-Signatur", hex::encode(mac.finalize().into_bytes()));
        }
        if !body.is_empty() {
            req = req.header("Content-Type", "application/json");
        }
        let a = self
            .transport
            .senden(req.body(body).map_err(|_| Fehler::Protokoll)?)?;
        match a.status {
            s if s == soll && a.daten.len() <= 1_048_576 => {
                serde_json::from_slice(&a.daten).map_err(|_| Fehler::Protokoll)
            }
            401 | 403 => Err(Fehler::Zugriff),
            404 => Err(Fehler::Unbekannt),
            status @ (425 | 429 | 503) => Err(Fehler::Spaeter {
                status,
                sekunden: a.retry_after,
            }),
            200..=299 => Err(Fehler::Protokoll),
            s => Err(Fehler::Http(s)),
        }
    }
}
impl<T: Transport> Siegeldienst for Client<T> {
    fn gesund(&self) -> Result<(), Fehler> {
        let v = self.ruf("/v1/gesund", None, 200)?;
        if v["status"] != "gesund" || v["datenbank"] != "ok" {
            return Err(Fehler::Protokoll);
        }
        Ok(())
    }
    fn einreichen(&self, hash: [u8; 32]) -> Result<Annahme, Fehler> {
        let h = hex::encode(hash);
        let v = self.ruf("/v1/hashes", Some(json!({"hashes":[h]})), 202)?;
        let [a] = v["angenommen"]
            .as_array()
            .ok_or(Fehler::Protokoll)?
            .as_slice()
        else {
            return Err(Fehler::Protokoll);
        };
        let log = a["log"].as_str().ok_or(Fehler::Protokoll)?;
        if a["hash"] != h
            || !log
                .strip_prefix("seals.ppc.at/log/")
                .is_some_and(|j| j.len() == 4 && j.bytes().all(|b| b.is_ascii_digit()))
        {
            return Err(Fehler::Protokoll);
        }
        Ok(Annahme {
            mandant: self.mandant,
            hash,
            log: log.into(),
            index: a["index"].as_u64().ok_or(Fehler::Protokoll)?,
        })
    }
    fn nachweis(&self, b: &Annahme) -> Result<Ungeprueft, Fehler> {
        if self.mandant != b.mandant {
            return Err(Fehler::Zugriff);
        }
        let h = hex::encode(b.hash);
        let v = self.ruf(&format!("/v1/nachweis/{h}"), None, 200)?;
        if v["format"] != "ppc-nachweis/1"
            || v["mandant"] != self.mandant.to_string()
            || v["hash"] != h
            || v["log"] != b.log
            || v["index"] != b.index
            || v["groesse"].as_u64().unwrap_or_default() <= b.index
            || !v["einschluss"].is_array()
            || !v["checkpoint"].is_string()
        {
            return Err(Fehler::Protokoll);
        }
        Ok(Ungeprueft(v))
    }
}
