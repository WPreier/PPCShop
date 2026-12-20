// Co-author: OpenAI Codex
//! Gemeinsamer HTTP-Client für Zeitstempeldienst, WORM-Speicher und
//! Signierdienst.
//!
//! * TLS over rustls with the crypto provider AWS-LC: X25519MLKEM768 will be first
//!   offered (ADR-30), as in the database connection.
//! * Root certificates: own file (`PEM`, z. The test CA of a simulator, for example,
//!   or the CA of your own object memory) or the Mozilla list.
//! * Fixed time limits so that a hanging service does not block the seal run.

use std::sync::Arc;
use std::time::Duration;

pub use ureq;
use ureq::Agent;
use ureq::tls::{Certificate, RootCerts, TlsConfig, TlsProvider};

/// Client settings.
#[derive(Debug, Clone, Default)]
pub struct Einstellung {
    /// root certificates in PEM format; `None` = Mozilla list.
    pub wurzeln_pem: Option<Vec<u8>>,
    /// Total time per request; default 30 s.
    pub zeitgrenze: Option<Duration>,
}

/// Build a client. HTTP status codes ≥ 400 are not errors so that callers can evaluate the
/// service's response themselves.
pub fn client(e: &Einstellung) -> Result<Agent, String> {
    let wurzeln = match &e.wurzeln_pem {
        None => RootCerts::WebPki,
        Some(pem) => {
            let mut v = Vec::new();
            for item in ureq::tls::parse_pem(pem) {
                if let ureq::tls::PemItem::Certificate(c) = item.map_err(|f| f.to_string())? {
                    v.push(c);
                }
            }
            if v.is_empty() {
                return Err("keine Zertifikate in der PEM-Datei".into());
            }
            RootCerts::Specific(Arc::new(v.iter().map(Certificate::to_owned).collect()))
        }
    };
    let tls = TlsConfig::builder()
        .provider(TlsProvider::Rustls)
        .unversioned_rustls_crypto_provider(Arc::new(rustls::crypto::aws_lc_rs::default_provider()))
        .root_certs(wurzeln)
        .build();
    Ok(Agent::config_builder()
        .tls_config(tls)
        .http_status_as_error(false)
        .timeout_connect(Some(Duration::from_secs(5)))
        .timeout_global(Some(
            e.zeitgrenze
                .unwrap_or(Duration::from_secs(30))
                .min(Duration::from_secs(30)),
        ))
        .user_agent(concat!("ppcshop/", env!("CARGO_PKG_VERSION")))
        .build()
        .new_agent())
}

/// Reads a complete answer, maximum `grenze` Bytes.
pub fn koerper(
    antwort: &mut ureq::http::Response<ureq::Body>,
    grenze: u64,
) -> Result<Vec<u8>, String> {
    antwort
        .body_mut()
        .with_config()
        .limit(grenze)
        .read_to_vec()
        .map_err(|e| e.to_string())
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used)]
    use super::*;

    #[test]
    fn pem_ohne_zertifikat_wird_abgelehnt() {
        let e = Einstellung {
            wurzeln_pem: Some(b"kein pem".to_vec()),
            zeitgrenze: None,
        };
        assert!(client(&e).is_err());
        assert!(client(&Einstellung::default()).is_ok());
    }
}

/// Base64 (standard alphabet with `=`), z. For `x-amz-checksum-sha256`.
pub fn base64(daten: &[u8]) -> String {
    const A: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut s = String::with_capacity(daten.len().div_ceil(3) * 4);
    for c in daten.chunks(3) {
        let n = (u32::from(c[0]) << 16)
            | (u32::from(*c.get(1).unwrap_or(&0)) << 8)
            | u32::from(*c.get(2).unwrap_or(&0));
        for i in 0..4 {
            if i <= c.len() {
                s.push(char::from(A[((n >> (18 - 6 * i)) & 63) as usize]));
            } else {
                s.push('=');
            }
        }
    }
    s
}

#[cfg(test)]
mod base64_tests {
    use super::base64;

    #[test]
    fn rfc4648_beispiele() {
        for (e, a) in [
            ("", ""),
            ("f", "Zg=="),
            ("fo", "Zm8="),
            ("foo", "Zm9v"),
            ("foob", "Zm9vYg=="),
            ("fooba", "Zm9vYmE="),
            ("foobar", "Zm9vYmFy"),
        ] {
            assert_eq!(base64(e.as_bytes()), a);
        }
    }
}
