// Co-Autor: OpenAI Codex
//! Verbindung zur Datenbank mit TLS 1.3 und hybridem Schlüsselaustausch.
//!
//! ShopPlan ADR-30 und Kap. 14: zuerst immer das Stärkste (X25519MLKEM768).
//! Ein klassischer Rückfall (X25519, P-256) ist nur erlaubt, wenn er
//! ausdrücklich eingeschaltet ist, und wird gezählt ([`rueckfaelle`]).
//! Die Kerndienste sprechen nie ohne TLS mit der Datenbank.
//!
//! Server weisen sich mit Let's-Encrypt-Zertifikaten aus (keine eigene PKI,
//! ADR-15); für Tests kann eine eigene Test-CA angegeben werden.

use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};

use postgres::config::SslMode;
use postgres::{Client, Config};
use rustls::crypto::CryptoProvider;
use rustls::crypto::aws_lc_rs::{self, kx_group};
use rustls::pki_types::CertificateDer;
use rustls::pki_types::pem::PemObject;
use rustls::{ClientConfig, RootCertStore};
use tokio_postgres_rustls::MakeRustlsConnect;

fn begrenzen(cfg: &mut Config) {
    cfg.connect_timeout(std::time::Duration::from_secs(5));
    let optionen = format!(
        "{} -c lock_timeout=3000 -c statement_timeout=15000 -c idle_in_transaction_session_timeout=10000",
        cfg.get_options().unwrap_or_default()
    );
    cfg.options(&optionen);
}

static RUECKFAELLE: AtomicU64 = AtomicU64::new(0);

/// Zahl der Verbindungen, die seit dem Start nur klassisch zustande kamen.
/// Wird von `ppc-probe` und der Überwachung als Messwert gelesen.
pub fn rueckfaelle() -> u64 {
    RUECKFAELLE.load(Ordering::Relaxed)
}

/// Ausgehandelter Schlüsselaustausch.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Schluesselaustausch {
    /// X25519MLKEM768 (hybrid, Post-Quanten).
    Hybrid,
    /// Nur klassisch (X25519 oder P-256): gezählter Rückfall.
    Klassisch,
}

/// Wem der Client vertraut und ob ein Rückfall erlaubt ist.
#[derive(Debug, Clone)]
pub struct TlsEinstellung {
    /// Vertrauenswürdige Wurzelzertifikate (PEM). Leer = keine Verbindung.
    pub wurzeln_pem: Vec<u8>,
    /// Klassischen Schlüsselaustausch zulassen, wenn der Server kein ML-KEM kann.
    pub rueckfall_erlaubt: bool,
}

#[derive(Debug)]
pub enum VerbindungsFehler {
    Adresse(String),
    Zertifikate(String),
    Tls(rustls::Error),
    /// Auch mit Rückfall (falls erlaubt) keine Verbindung.
    Datenbank(postgres::Error),
}

impl std::fmt::Display for VerbindungsFehler {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Adresse(e) => write!(f, "Datenbankadresse: {e}"),
            Self::Zertifikate(e) => write!(f, "Wurzelzertifikate: {e}"),
            Self::Tls(e) => write!(f, "TLS-Einstellung: {e}"),
            Self::Datenbank(e) => write!(f, "Verbindung: {e}"),
        }
    }
}

impl std::error::Error for VerbindungsFehler {}

/// Verbindet mit TLS 1.3. Versucht zuerst nur X25519MLKEM768; scheitert das
/// und ist der Rückfall erlaubt, wird klassisch verbunden und gezählt.
pub fn verbinden(
    adresse: &str,
    tls: &TlsEinstellung,
) -> Result<(Client, Schluesselaustausch), VerbindungsFehler> {
    let mut cfg: Config = adresse
        .parse()
        .map_err(|e: postgres::Error| VerbindungsFehler::Adresse(e.to_string()))?;
    begrenzen(&mut cfg);
    cfg.ssl_mode(SslMode::Require);
    let wurzeln = wurzeln_laden(&tls.wurzeln_pem)?;

    let streng = client_config(&wurzeln, &[kx_group::X25519MLKEM768])?;
    match cfg.connect(MakeRustlsConnect::new(streng)) {
        Ok(c) => Ok((c, Schluesselaustausch::Hybrid)),
        Err(e) if !tls.rueckfall_erlaubt => Err(VerbindungsFehler::Datenbank(e)),
        Err(_) => {
            let klassisch = client_config(&wurzeln, &[kx_group::X25519, kx_group::SECP256R1])?;
            let c = cfg
                .connect(MakeRustlsConnect::new(klassisch))
                .map_err(VerbindungsFehler::Datenbank)?;
            RUECKFAELLE.fetch_add(1, Ordering::Relaxed);
            Ok((c, Schluesselaustausch::Klassisch))
        }
    }
}

fn wurzeln_laden(pem: &[u8]) -> Result<RootCertStore, VerbindungsFehler> {
    let mut store = RootCertStore::empty();
    for zert in CertificateDer::pem_slice_iter(pem) {
        let zert = zert.map_err(|e| VerbindungsFehler::Zertifikate(e.to_string()))?;
        store
            .add(zert)
            .map_err(|e| VerbindungsFehler::Zertifikate(e.to_string()))?;
    }
    if store.is_empty() {
        return Err(VerbindungsFehler::Zertifikate(
            "kein Zertifikat gefunden".into(),
        ));
    }
    Ok(store)
}

fn client_config(
    wurzeln: &RootCertStore,
    gruppen: &[&'static dyn rustls::crypto::SupportedKxGroup],
) -> Result<ClientConfig, VerbindungsFehler> {
    let provider = CryptoProvider {
        kx_groups: gruppen.to_vec(),
        ..aws_lc_rs::default_provider()
    };
    Ok(ClientConfig::builder_with_provider(Arc::new(provider))
        .with_protocol_versions(&[&rustls::version::TLS13])
        .map_err(VerbindungsFehler::Tls)?
        .with_root_certificates(wurzeln.clone())
        .with_no_client_auth())
}

/// Verbindet nach den Umgebungsvariablen der Dienste:
/// `PPC_DATABASE_CA` (Wurzelzertifikate, PEM) schaltet TLS ein,
/// `PPC_DATABASE_TLS_RUECKFALL=1` erlaubt den gezählten klassischen Rückfall.
/// Ohne TLS nur über lokale Unix-Sockets.
pub fn verbinden_aus_umgebung(url: &str) -> Result<Client, String> {
    if let Ok(pfad) = std::env::var("PPC_DATABASE_CA") {
        let wurzeln_pem = std::fs::read(&pfad).map_err(|e| format!("{pfad}: {e}"))?;
        let rueckfall_erlaubt = std::env::var("PPC_DATABASE_TLS_RUECKFALL").as_deref() == Ok("1");
        let (c, art) = verbinden(
            url,
            &TlsEinstellung {
                wurzeln_pem,
                rueckfall_erlaubt,
            },
        )
        .map_err(|e| e.to_string())?;
        if art == Schluesselaustausch::Klassisch {
            eprintln!(
                "WARNUNG: Datenbank nur klassisch verbunden (Rückfall Nr. {})",
                rueckfaelle()
            );
        }
        return Ok(c);
    }
    let mut cfg: Config = url.parse().map_err(|e| format!("Datenbankadresse: {e}"))?;
    let nur_socket = !cfg.get_hosts().is_empty() && cfg.get_hosts().iter().all(ist_socket);
    if !nur_socket {
        return Err("Netzverbindung zur Datenbank nur mit TLS: PPC_DATABASE_CA setzen".into());
    }
    begrenzen(&mut cfg);
    cfg.connect(postgres::NoTls)
        .map_err(|e| format!("Datenbank: {e}"))
}

#[cfg(unix)]
fn ist_socket(h: &postgres::config::Host) -> bool {
    matches!(h, postgres::config::Host::Unix(_))
}

#[cfg(not(unix))]
fn ist_socket(_h: &postgres::config::Host) -> bool {
    false
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ohne_zertifikat_keine_verbindung() {
        let e = wurzeln_laden(b"").unwrap_err();
        assert!(e.to_string().contains("kein Zertifikat"));
    }
}
