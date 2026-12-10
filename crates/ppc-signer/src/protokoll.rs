//! Signier-Protokoll v1 zwischen App-VM und Signier-VM.
//!
//! Jede Anfrage trägt vier Köpfe:
//!
//! | Kopf | Inhalt |
//! |---|---|
//! | `PPC-Client` | Kennung des Clients, z. B. `ppc-ledger-app1` |
//! | `PPC-Zeit` | Unix-Sekunden; der Dienst nimmt höchstens 120 s Abweichung an |
//! | `PPC-Nonce` | 32 Hex-Zeichen Zufall; jede Nonce gilt nur einmal |
//! | `PPC-Signatur` | HMAC-SHA256 (hex) mit dem Geheimnis des Clients über die Signierzeile |
//!
//! Signierzeile: `PPC-SIGNER-v1\n<METHODE>\n<PFAD>\n<Client>\n<Zeit>\n<Nonce>\n<SHA-256 des Körpers, hex>`.
//!
//! Die Antwort braucht keinen eigenen HMAC: Ein Siegel trägt die Signaturen des
//! Dienstes, der Client prüft sie mit den bekannten öffentlichen Schlüsseln.

use hmac::{Hmac, Mac};
use sha2::{Digest, Sha256};

type HmacSha256 = Hmac<Sha256>;

pub const KOPF_CLIENT: &str = "PPC-Client";
pub const KOPF_ZEIT: &str = "PPC-Zeit";
pub const KOPF_NONCE: &str = "PPC-Nonce";
pub const KOPF_SIGNATUR: &str = "PPC-Signatur";
/// Höchste Abweichung der Uhr in Sekunden.
pub const ZEITFENSTER: i64 = 120;
/// Mindestlänge eines Client-Geheimnisses in Bytes.
pub const GEHEIMNIS_MIN: usize = 32;

/// Kennung des Signierprotokolls (erste Zeile der Signierzeile).
pub const PROTOKOLL_SIGNER: &str = "PPC-SIGNER-v1";

/// Die Zeile, über die der HMAC gebildet wird (Signierdienst SD-01).
pub fn signierzeile(
    methode: &str,
    pfad: &str,
    client: &str,
    zeit: i64,
    nonce: &str,
    koerper: &[u8],
) -> String {
    signierzeile_fuer(
        PROTOKOLL_SIGNER,
        methode,
        pfad,
        client,
        zeit,
        nonce,
        koerper,
    )
}

/// Dieselbe Signierzeile für einen anderen Dienst mit eigener Protokollkennung
/// (z. B. `PPC-CRADIPA-v1`, SD-04 bis SD-09). Die Kennung trennt die Dienste:
/// eine Signatur für den einen gilt nie beim anderen, auch bei gleichem Geheimnis.
pub fn signierzeile_fuer(
    protokoll: &str,
    methode: &str,
    pfad: &str,
    client: &str,
    zeit: i64,
    nonce: &str,
    koerper: &[u8],
) -> String {
    format!(
        "{protokoll}\n{methode}\n{pfad}\n{client}\n{zeit}\n{nonce}\n{}",
        hex::encode(Sha256::digest(koerper))
    )
}

fn mac(geheimnis: &[u8]) -> HmacSha256 {
    <HmacSha256 as Mac>::new_from_slice(geheimnis)
        .unwrap_or_else(|_| unreachable!("HMAC nimmt jede Schlüssellänge"))
}

/// HMAC über die Signierzeile (hex).
pub fn hmac_hex(geheimnis: &[u8], zeile: &str) -> String {
    let mut m = mac(geheimnis);
    m.update(zeile.as_bytes());
    hex::encode(m.finalize().into_bytes())
}

/// Prüft einen HMAC in konstanter Zeit.
pub fn hmac_pruefen(geheimnis: &[u8], zeile: &str, sig_hex: &str) -> bool {
    let Ok(sig) = hex::decode(sig_hex) else {
        return false;
    };
    let mut m = mac(geheimnis);
    m.update(zeile.as_bytes());
    m.verify_slice(&sig).is_ok()
}

/// Gültige Nonce: genau 32 Hex-Zeichen (Kleinbuchstaben).
pub fn nonce_gueltig(n: &str) -> bool {
    n.len() == 32
        && n.bytes()
            .all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hmac_rfc4231_fall_2() {
        // RFC 4231, Testfall 2 (Schlüssel "Jefe").
        assert_eq!(
            hmac_hex(b"Jefe", "what do ya want for nothing?"),
            "5bdcc146bf60754e6a042426089575c75a003f089d2739839dec58b964ec3843"
        );
        let z = signierzeile("POST", "/v1/journal-siegel", "c", 1, &"0".repeat(32), b"{}");
        let s = hmac_hex(&[1; 32], &z);
        assert!(hmac_pruefen(&[1; 32], &z, &s));
        assert!(!hmac_pruefen(&[2; 32], &z, &s));
        assert!(!hmac_pruefen(&[1; 32], &z, "zz"));
        assert!(nonce_gueltig(&"a1".repeat(16)) && !nonce_gueltig("A1"));
    }
}
