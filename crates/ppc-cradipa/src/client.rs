//! Client für `cradipa-edge` (SD-04 bis SD-07). Jede Anfrage ist nach HMAC v1
//! angemeldet (Köpfe wie SD-01, erste Zeile der Signierzeile
//! [`crate::PROTOKOLL`]); der Pfad in der Signierzeile enthält den
//! Abfrageteil genau wie gesendet.
//!
//! Zeitgrenzen: 5 s je Anfrage, Packplatz (PPWR) 2 s. Bis zu 3 Wiederholungen
//! bei Ausfall (Verbindung, Zeitüberschreitung, HTTP 502/503/504) mit 200,
//! 400 und 800 ms Wartezeit; jede Wiederholung mit neuer Nonce und Zeit.
//! Schreibende Aufrufe tragen `Idempotency-Key`, damit eine Wiederholung
//! nichts doppelt bucht.

use std::time::Duration;

use ppc_signer::protokoll::{
    GEHEIMNIS_MIN, KOPF_CLIENT, KOPF_NONCE, KOPF_SIGNATUR, KOPF_ZEIT, hmac_hex, signierzeile_fuer,
};
use serde::Deserialize;
use serde::de::DeserializeOwned;

use crate::antworten::{
    EnisaAnfrage, Entscheidung, EprBuchung, EprSumme, Pass, PpwrAnfrage, PpwrBewertung,
    Produktstand,
};
use crate::cce::Umschlag;

/// Größte Antwort in Bytes (Pass mit QR-SVG, Katalogabgleich).
const ANTWORT_MAX: u64 = 4 << 20;
const WARTEN_MS: [u64; 3] = [200, 400, 800];

/// Fehler eines Aufrufs.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Fehler {
    /// Dienst nicht erreichbar oder überlastet (nach allen Wiederholungen).
    Ausfall(String),
    /// Dienst hat fachlich abgelehnt (4xx, 500).
    Abgelehnt { status: u16, text: String },
    /// Antwort nicht im erwarteten Format.
    Antwort(String),
    /// Fehler auf Shop-Seite (Eingabe, Zwischenspeicher).
    Lokal(String),
}

impl Fehler {
    /// Ausfall: Rückfall erlaubt (Kap. 50 §3).
    pub fn ausfall(&self) -> bool {
        matches!(self, Self::Ausfall(_))
    }
}

impl std::fmt::Display for Fehler {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Ausfall(t) => write!(f, "CRADiPa nicht erreichbar: {t}"),
            Self::Abgelehnt { status, text } => write!(f, "CRADiPa lehnt ab: HTTP {status} {text}"),
            Self::Antwort(t) => write!(f, "CRADiPa-Antwort unbrauchbar: {t}"),
            Self::Lokal(t) => write!(f, "{t}"),
        }
    }
}

impl std::error::Error for Fehler {}

/// Antwort auf `GET /health`.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
pub struct Gesundheit {
    pub status: String,
    pub service: String,
    pub version: String,
}

/// Zugang zu `cradipa-edge`.
pub struct Cradipa {
    basis: String,
    client: String,
    geheimnis: Vec<u8>,
    agent: ppc_netz::ureq::Agent,
    agent_packplatz: ppc_netz::ureq::Agent,
    warten: bool,
}

impl std::fmt::Debug for Cradipa {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Cradipa")
            .field("basis", &self.basis)
            .field("client", &self.client)
            .finish_non_exhaustive()
    }
}

/// Wert für den Abfrageteil: nur Buchstaben, Ziffern und `-`.
fn abfragewert(s: &str) -> Result<&str, Fehler> {
    if !s.is_empty() && s.len() <= 32 && s.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'-') {
        Ok(s)
    } else {
        Err(Fehler::Lokal(format!("Abfragewert {s:?} ungültig")))
    }
}

fn gtin(g: &str) -> Result<&str, Fehler> {
    if crate::gtin_gueltig(g) {
        Ok(g)
    } else {
        Err(Fehler::Lokal(format!("GTIN {g} ungültig")))
    }
}

fn zufall_hex() -> Result<String, Fehler> {
    use std::io::Read;
    let mut b = [0u8; 16];
    std::fs::File::open("/dev/urandom")
        .and_then(|mut f| f.read_exact(&mut b))
        .map_err(|e| Fehler::Lokal(format!("Zufall: {e}")))?;
    Ok(hex::encode(b))
}

/// Versionsvergleich `a.b.c` gegen [`crate::CRADIPA_MIN_VERSION`].
pub fn version_ausreichend(v: &str) -> bool {
    let mut t = v.trim_start_matches('v').split(['.', '-', '+']);
    let mut n = || t.next().and_then(|x| x.parse::<u64>().ok());
    match (n(), n(), n()) {
        (Some(a), Some(b), Some(c)) => (a, b, c) >= crate::CRADIPA_MIN_VERSION,
        _ => false,
    }
}

impl Cradipa {
    /// `basis` z. B. `http://127.0.0.1:8787`; `client` die Kennung des Shops
    /// bei CRADiPa (Vorschlag `ppcshop`), `geheimnis` mindestens 32 Bytes.
    pub fn neu(
        basis: &str,
        client: &str,
        geheimnis: Vec<u8>,
        wurzeln_pem: Option<Vec<u8>>,
    ) -> Result<Self, String> {
        if geheimnis.len() < GEHEIMNIS_MIN {
            return Err("Geheimnis zu kurz".into());
        }
        let netz = |s| ppc_netz::Einstellung {
            wurzeln_pem: wurzeln_pem.clone(),
            zeitgrenze: Some(Duration::from_secs(s)),
        };
        Ok(Self {
            basis: basis.trim_end_matches('/').to_string(),
            client: client.to_string(),
            geheimnis,
            agent: ppc_netz::client(&netz(5))?,
            agent_packplatz: ppc_netz::client(&netz(2))?,
            warten: true,
        })
    }

    /// Für Tests: Wiederholungen ohne Wartezeit.
    pub fn ohne_warten(mut self) -> Self {
        self.warten = false;
        self
    }

    fn einmal(
        &self,
        agent: &ppc_netz::ureq::Agent,
        methode: &str,
        pfad: &str,
        koerper: &[u8],
        idem: Option<&str>,
    ) -> Result<(u16, Vec<u8>), Fehler> {
        let zeit = jiff::Timestamp::now().as_second();
        let nonce = zufall_hex()?;
        let sig = hmac_hex(
            &self.geheimnis,
            &signierzeile_fuer(
                crate::PROTOKOLL,
                methode,
                pfad,
                &self.client,
                zeit,
                &nonce,
                koerper,
            ),
        );
        let mut r = ppc_netz::ureq::http::Request::builder()
            .method(methode)
            .uri(format!("{}{pfad}", self.basis))
            .header(KOPF_CLIENT, &self.client)
            .header(KOPF_ZEIT, zeit.to_string())
            .header(KOPF_NONCE, &nonce)
            .header(KOPF_SIGNATUR, sig)
            .header("Accept", "application/json");
        if !koerper.is_empty() {
            r = r.header("Content-Type", "application/json");
        }
        if let Some(k) = idem {
            r = r.header("Idempotency-Key", k);
        }
        let req = r
            .body(koerper.to_vec())
            .map_err(|e| Fehler::Lokal(e.to_string()))?;
        let mut a = agent.run(req).map_err(|e| Fehler::Ausfall(e.to_string()))?;
        let s = a.status().as_u16();
        let k = ppc_netz::koerper(&mut a, ANTWORT_MAX).map_err(Fehler::Ausfall)?;
        Ok((s, k))
    }

    fn anfrage(
        &self,
        packplatz: bool,
        methode: &str,
        pfad: &str,
        koerper: &[u8],
        idem: Option<&str>,
    ) -> Result<Vec<u8>, Fehler> {
        self.anfrage_mit(packplatz, WARTEN_MS.len(), methode, pfad, koerper, idem)
    }

    fn anfrage_mit(
        &self,
        packplatz: bool,
        wiederholungen: usize,
        methode: &str,
        pfad: &str,
        koerper: &[u8],
        idem: Option<&str>,
    ) -> Result<Vec<u8>, Fehler> {
        let agent = if packplatz {
            &self.agent_packplatz
        } else {
            &self.agent
        };
        let mut letzter = Fehler::Ausfall("kein Versuch".into());
        let versuche = std::iter::once(0).chain(WARTEN_MS.into_iter().take(wiederholungen));
        for (i, ms) in versuche.enumerate() {
            if i > 0 && self.warten {
                std::thread::sleep(Duration::from_millis(ms));
            }
            match self.einmal(agent, methode, pfad, koerper, idem) {
                Ok((s, k)) if (200..300).contains(&s) => return Ok(k),
                Ok((s @ (502..=504), k)) => {
                    letzter = Fehler::Ausfall(format!("HTTP {s} {}", String::from_utf8_lossy(&k)));
                }
                Ok((status, k)) => {
                    return Err(Fehler::Abgelehnt {
                        status,
                        text: String::from_utf8_lossy(&k).chars().take(500).collect(),
                    });
                }
                Err(f @ Fehler::Ausfall(_)) => letzter = f,
                Err(f) => return Err(f),
            }
        }
        Err(letzter)
    }

    fn json<T: DeserializeOwned>(b: &[u8]) -> Result<T, Fehler> {
        serde_json::from_slice(b).map_err(|e| Fehler::Antwort(e.to_string()))
    }

    fn json_koerper<T: serde::Serialize>(w: &T) -> Result<Vec<u8>, Fehler> {
        serde_json::to_vec(w).map_err(|e| Fehler::Lokal(e.to_string()))
    }

    /// `GET /health` und Mindestversion (Prüfung beim Start).
    pub fn gesund(&self) -> Result<Gesundheit, Fehler> {
        let g: Gesundheit = Self::json(&self.anfrage(false, "GET", "/health", b"", None)?)?;
        if g.status != "ok" || !version_ausreichend(&g.version) {
            return Err(Fehler::Antwort(format!(
                "Dienst {} Version {} Status {}",
                g.service, g.version, g.status
            )));
        }
        Ok(g)
    }

    /// SD-04: Umschlag speichern (`POST /api/v1/products`). Idempotenz über
    /// den CCE-Hash. Ergebnis: CCE-Hash für das Journal.
    pub fn produkt_speichern(&self, u: &Umschlag) -> Result<String, Fehler> {
        u.pruefen().map_err(Fehler::Lokal)?;
        let hash = u.hash_hex().map_err(Fehler::Lokal)?;
        let b = Self::json_koerper(u)?;
        self.anfrage(false, "POST", "/api/v1/products", &b, Some(&hash))?;
        Ok(hash)
    }

    /// SD-04: Ampel je Land (`GET /api/v1/products/{gtin}?country=&date=`).
    pub fn produkt_bewerten(
        &self,
        g: &str,
        land: &str,
        datum: &str,
    ) -> Result<Produktstand, Fehler> {
        let pfad = format!(
            "/api/v1/products/{}?country={}&date={}",
            gtin(g)?,
            abfragewert(land)?,
            abfragewert(datum)?
        );
        Self::json(&self.anfrage(false, "GET", &pfad, b"", None)?)
    }

    /// SD-04 ganz: speichern, dann je Zielland bewerten. Der zurückgegebene
    /// Hash und die Entscheidungen gehen ins Journal (`COMPLIANCE_GEPRUEFT`).
    pub fn pruefen_und_speichern(
        &self,
        u: &Umschlag,
        laender: &[&str],
        datum: &str,
    ) -> Result<(String, Vec<(String, Entscheidung)>), Fehler> {
        let hash = self.produkt_speichern(u)?;
        let mut v = Vec::with_capacity(laender.len());
        for l in laender {
            let s = self.produkt_bewerten(&u.product_identity.gtin, l, datum)?;
            if s.envelope != *u {
                return Err(Fehler::Antwort(
                    "CRADiPa hat einen anderen Umschlag gespeichert".into(),
                ));
            }
            v.push(((*l).to_string(), s.policy_decision));
        }
        Ok((hash, v))
    }

    /// SD-07: öffentliche Projektion für `ppc-sitegen`.
    pub fn pass(&self, g: &str, land: &str, sprache: &str) -> Result<Pass, Fehler> {
        let pfad = format!(
            "/api/v1/public/passport/{}?country={}&lang={}",
            gtin(g)?,
            abfragewert(land)?,
            abfragewert(sprache)?
        );
        let p: Pass = Self::json(&self.anfrage(false, "GET", &pfad, b"", None)?)?;
        if p.gtin != g {
            return Err(Fehler::Antwort(format!("Pass für {} statt {g}", p.gtin)));
        }
        Ok(p)
    }

    /// SD-05: Leerraum am Packplatz (2 s Zeitgrenze).
    pub fn ppwr_bewerten(&self, a: &PpwrAnfrage) -> Result<PpwrBewertung, Fehler> {
        let b = Self::json_koerper(a)?;
        Self::json(&self.anfrage(true, "POST", "/api/v1/ppwr/assess", &b, None)?)
    }

    /// SD-05: EPR-Buchung je Sendung und Material; `schluessel` z. B.
    /// `<Sendungsnummer>:<Materialcode>`.
    ///
    /// **Ohne Wiederholung**, solange CRADiPa `Idempotency-Key` nicht
    /// auswertet (Befund CR-08): eine Wiederholung nach einer verlorenen
    /// Antwort würde die Masse doppelt zählen. Bei Ausfall markiert der Shop
    /// die Sendung zur Nachbuchung.
    pub fn epr_buchen(&self, e: &EprBuchung, schluessel: &str) -> Result<(), Fehler> {
        let b = Self::json_koerper(e)?;
        self.anfrage_mit(false, 0, "POST", "/api/v1/epr/record", &b, Some(schluessel))?;
        Ok(())
    }

    /// SD-05: Summe je Zeitraum (`JJJJ-MM`).
    pub fn epr_summe(&self, periode: &str) -> Result<EprSumme, Fehler> {
        let pfad = format!("/api/v1/epr/summary?period={}", abfragewert(periode)?);
        Self::json(&self.anfrage(false, "GET", &pfad, b"", None)?)
    }

    /// SD-06: Abgleich aller Produkte mit den Feeds.
    pub fn monitoring_scan(&self) -> Result<serde_json::Value, Fehler> {
        Self::json(&self.anfrage(false, "GET", "/api/v1/monitoring/scan", b"", None)?)
    }

    /// SD-06: ENISA-Meldungsentwurf; abgeschickt wird nur durch Wolfgang (Stufe 3).
    pub fn enisa_entwurf(&self, a: &EnisaAnfrage) -> Result<serde_json::Value, Fehler> {
        gtin(&a.gtin)?;
        let b = Self::json_koerper(a)?;
        Self::json(&self.anfrage(false, "POST", "/api/v1/monitoring/enisa-draft", &b, None)?)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn version_und_abfragewerte() {
        assert!(version_ausreichend("0.9.0"));
        assert!(version_ausreichend("v0.10.0"));
        assert!(version_ausreichend("1.0.0-rc1"));
        assert!(!version_ausreichend("0.8.9"));
        assert!(!version_ausreichend("kaputt"));
        assert!(abfragewert("AT").is_ok());
        assert!(abfragewert("2027-02-18").is_ok());
        assert!(abfragewert("AT&x=1").is_err());
        assert!(abfragewert("").is_err());
    }
}
