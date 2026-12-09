//! Client der App-VM für den Signierdienst (Protokoll v1, [`crate::protokoll`]).

use ppc_siegel::{OeffentlicheSchluessel, Siegel, Siegelkoerper};

use crate::SiegelSignieren;
use crate::protokoll::{KOPF_CLIENT, KOPF_NONCE, KOPF_SIGNATUR, KOPF_ZEIT, hmac_hex, signierzeile};

/// Zugang zum Signierdienst über das Netz.
pub struct Entfernt {
    pub basis: String,
    pub client: String,
    geheimnis: Vec<u8>,
    agent: ppc_netz::ureq::Agent,
    /// Öffentliche Schlüssel, mit denen jede Antwort geprüft wird.
    pub schluessel: Vec<OeffentlicheSchluessel>,
}

impl std::fmt::Debug for Entfernt {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Entfernt")
            .field("basis", &self.basis)
            .field("client", &self.client)
            .finish_non_exhaustive()
    }
}

impl Entfernt {
    /// `basis` z. B. `http://10.0.5.10:7443`; `schluessel` aus dem Repository
    /// bzw. der Konfiguration, nie vom Dienst selbst übernommen.
    pub fn neu(
        basis: &str,
        client: &str,
        geheimnis: Vec<u8>,
        schluessel: Vec<OeffentlicheSchluessel>,
        netz: &ppc_netz::Einstellung,
    ) -> Result<Self, String> {
        if geheimnis.len() < crate::protokoll::GEHEIMNIS_MIN {
            return Err("Geheimnis zu kurz".into());
        }
        Ok(Self {
            basis: basis.trim_end_matches('/').to_string(),
            client: client.to_string(),
            geheimnis,
            agent: ppc_netz::client(netz)?,
            schluessel,
        })
    }

    fn anfrage(&self, methode: &str, pfad: &str, koerper: &[u8]) -> Result<(u16, Vec<u8>), String> {
        let zeit = jiff::Timestamp::now().as_second();
        let mut n = [0u8; 16];
        getrandom(&mut n)?;
        let nonce = hex::encode(n);
        let sig = hmac_hex(
            &self.geheimnis,
            &signierzeile(methode, pfad, &self.client, zeit, &nonce, koerper),
        );
        let req = ppc_netz::ureq::http::Request::builder()
            .method(methode)
            .uri(format!("{}{pfad}", self.basis))
            .header(KOPF_CLIENT, &self.client)
            .header(KOPF_ZEIT, zeit.to_string())
            .header(KOPF_NONCE, &nonce)
            .header(KOPF_SIGNATUR, sig)
            .header("Content-Type", "application/json")
            .body(koerper.to_vec())
            .map_err(|e| e.to_string())?;
        let mut a = self
            .agent
            .run(req)
            .map_err(|e| format!("Signierdienst: {e}"))?;
        let s = a.status().as_u16();
        Ok((s, ppc_netz::koerper(&mut a, 1 << 20)?))
    }

    /// Öffentliche Schlüssel, die der Dienst meldet (zum Abgleich mit der Konfiguration).
    pub fn schluessel_abfragen(&self) -> Result<Vec<OeffentlicheSchluessel>, String> {
        let (s, k) = self.anfrage("GET", "/v1/schluessel", b"")?;
        if s != 200 {
            return Err(format!(
                "Signierdienst: HTTP {s} {}",
                String::from_utf8_lossy(&k)
            ));
        }
        serde_json::from_slice(&k).map_err(|e| e.to_string())
    }
}

fn getrandom(b: &mut [u8]) -> Result<(), String> {
    use std::io::Read;
    std::fs::File::open("/dev/urandom")
        .and_then(|mut f| f.read_exact(b))
        .map_err(|e| format!("Zufall: {e}"))
}

impl SiegelSignieren for Entfernt {
    fn signieren_lassen(&self, k: &Siegelkoerper) -> Result<Siegel, String> {
        let body = serde_json::to_vec(k).map_err(|e| e.to_string())?;
        let (s, antwort) = self.anfrage("POST", "/v1/journal-siegel", &body)?;
        if s != 200 {
            return Err(format!(
                "Signierdienst lehnt ab: HTTP {s} {}",
                String::from_utf8_lossy(&antwort)
            ));
        }
        let siegel: Siegel = serde_json::from_slice(&antwort).map_err(|e| e.to_string())?;
        // Der Dienst darf nichts anderes signiert haben als verlangt …
        if siegel.siegel != *k {
            return Err("Signierdienst hat einen anderen Siegelkörper signiert".into());
        }
        // … und beide Signaturen müssen mit dem konfigurierten Schlüssel gültig sein.
        let oeff = self
            .schluessel
            .iter()
            .find(|o| o.id == k.schluessel)
            .ok_or_else(|| format!("öffentlicher Schlüssel {} nicht konfiguriert", k.schluessel))?;
        ppc_siegel::pruefen(&siegel, oeff).map_err(|e| e.to_string())?;
        Ok(siegel)
    }
}
