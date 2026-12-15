//! Prüfung von Passkeys als Relying Party (W3C WebAuthn Level 3).
//!
//! Auslegung A-ADM-02 (docs/admin-api.md): eigene, schmale Prüfung auf der schon
//! geprüften Kryptobibliothek AWS-LC statt einer großen WebAuthn-Bibliothek.
//! Geprüft wird alles, was die Spezifikation für Registrierung (§7.1) und
//! Anmeldung (§7.2) verlangt, mit diesen Grenzen:
//!
//! * Verfahren: ES256 (−7), EdDSA/Ed25519 (−8), RS256 (−257). Windows Hello
//!   nutzt ES256 oder RS256, FIDO2-Schlüssel ES256 oder EdDSA.
//! * Benutzerprüfung (UV) ist immer Pflicht, ebenso Anwesenheit (UP).
//! * Die Attestierung wird gelesen und ihr Format gespeichert, aber nicht gegen
//!   die FIDO-Metadaten (MDS3) geprüft. „Hardware-Schlüssel“ heißt hier: der
//!   Schlüssel meldet BE = 0 (nicht synchronisierbar). Abgesichert ist das,
//!   weil ein neuer Schlüssel selbst eine Aktion der Stufe 4 ist.
//! * Zähler: steigt er nicht, obwohl er schon einmal > 0 war, wird abgelehnt
//!   (geklonter Schlüssel).

use aws_lc_rs::signature::{self, RsaPublicKeyComponents, UnparsedPublicKey};
use serde::Deserialize;
use sha2::{Digest, Sha256};

use crate::b64;
use crate::cbor::{self, Wert};

/// COSE-Algorithmen.
pub const ES256: i32 = -7;
pub const EDDSA: i32 = -8;
pub const RS256: i32 = -257;

const FLAG_UP: u8 = 0x01;
const FLAG_UV: u8 = 0x04;
const FLAG_BE: u8 = 0x08;
const FLAG_BS: u8 = 0x10;
const FLAG_AT: u8 = 0x40;
const FLAG_ED: u8 = 0x80;

/// Was der Dienst über sich weiß.
#[derive(Debug, Clone)]
pub struct Partei {
    /// RP-ID, z. B. `admin.ppcshop.online`.
    pub rp_id: String,
    /// Zulässige Origins, z. B. `https://admin.ppcshop.online`.
    pub origins: Vec<String>,
}

/// Fehler bei der Prüfung. Die Texte gehen nur ins Anmeldeprotokoll; der
/// Client bekommt eine allgemeine Ablehnung.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Abgelehnt(pub String);

impl std::fmt::Display for Abgelehnt {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.0)
    }
}

fn nein<T>(t: impl Into<String>) -> Result<T, Abgelehnt> {
    Err(Abgelehnt(t.into()))
}

impl From<cbor::CborFehler> for Abgelehnt {
    fn from(e: cbor::CborFehler) -> Self {
        Abgelehnt(e.to_string())
    }
}

/// Geprüfte Authenticator-Daten.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AuthDaten {
    pub flags: u8,
    pub zaehler: u32,
    /// Nur bei der Registrierung.
    pub schluessel: Option<NeuerSchluessel>,
}

impl AuthDaten {
    pub fn sicherbar(&self) -> bool {
        self.flags & FLAG_BE != 0
    }
}

/// Ein bei der Registrierung gemeldeter Schlüssel.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NeuerSchluessel {
    pub aaguid: [u8; 16],
    pub credential_id: Vec<u8>,
    /// COSE-Schlüssel, genau so wie gemeldet (wird gespeichert).
    pub cose: Vec<u8>,
    pub alg: i32,
}

/// Liest und prüft `authenticatorData` (§6.1).
pub fn auth_daten(d: &[u8], p: &Partei) -> Result<AuthDaten, Abgelehnt> {
    if d.len() < 37 {
        return nein("authenticatorData zu kurz");
    }
    if d[..32] != *Sha256::digest(p.rp_id.as_bytes()) {
        return nein("rpIdHash passt nicht");
    }
    let flags = d[32];
    if flags & FLAG_UP == 0 {
        return nein("Anwesenheit (UP) fehlt");
    }
    if flags & FLAG_UV == 0 {
        return nein("Benutzerprüfung (UV) fehlt");
    }
    if flags & FLAG_BS != 0 && flags & FLAG_BE == 0 {
        return nein("BS ohne BE");
    }
    let zaehler = u32::from_be_bytes([d[33], d[34], d[35], d[36]]);
    let mut rest = &d[37..];
    let mut schluessel = None;
    if flags & FLAG_AT != 0 {
        if rest.len() < 18 {
            return nein("attestedCredentialData zu kurz");
        }
        let mut aaguid = [0u8; 16];
        aaguid.copy_from_slice(&rest[..16]);
        let n = usize::from(u16::from_be_bytes([rest[16], rest[17]]));
        if !(16..=1023).contains(&n) || rest.len() < 18 + n {
            return nein("credentialId ungültig");
        }
        let credential_id = rest[18..18 + n].to_vec();
        rest = &rest[18 + n..];
        let (wert, laenge) = cbor::lesen_anfang(rest)?;
        let cose = rest[..laenge].to_vec();
        let alg = Oeffentlich::aus_cose(&wert)?.alg();
        rest = &rest[laenge..];
        schluessel = Some(NeuerSchluessel {
            aaguid,
            credential_id,
            cose,
            alg,
        });
    }
    if flags & FLAG_ED != 0 {
        let (_, laenge) = cbor::lesen_anfang(rest)?;
        rest = &rest[laenge..];
    }
    if !rest.is_empty() {
        return nein("Bytes nach authenticatorData");
    }
    Ok(AuthDaten {
        flags,
        zaehler,
        schluessel,
    })
}

#[derive(Deserialize)]
struct ClientData {
    #[serde(rename = "type")]
    typ: String,
    challenge: String,
    origin: String,
    #[serde(rename = "crossOrigin", default)]
    cross_origin: bool,
}

/// Prüft `clientDataJSON` (§7.1 Schritte 7 bis 10, §7.2 Schritte 11 bis 14).
pub fn client_daten(json: &[u8], typ: &str, challenge: &[u8], p: &Partei) -> Result<(), Abgelehnt> {
    let c: ClientData =
        serde_json::from_slice(json).map_err(|e| Abgelehnt(format!("clientDataJSON: {e}")))?;
    if c.typ != typ {
        return nein(format!("type {} statt {typ}", c.typ));
    }
    let Some(ch) = b64::decode(&c.challenge) else {
        return nein("challenge nicht base64url");
    };
    if !konstant_gleich(&ch, challenge) {
        return nein("challenge passt nicht");
    }
    if !p.origins.contains(&c.origin) {
        return nein(format!("origin {} nicht zugelassen", c.origin));
    }
    if c.cross_origin {
        return nein("crossOrigin");
    }
    Ok(())
}

fn konstant_gleich(a: &[u8], b: &[u8]) -> bool {
    a.len() == b.len() && a.iter().zip(b).fold(0u8, |acc, (x, y)| acc | (x ^ y)) == 0
}

/// Öffentlicher Schlüssel aus COSE (RFC 9053).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Oeffentlich {
    Es256 { punkt: Vec<u8> },
    Ed25519 { x: Vec<u8> },
    Rs256 { n: Vec<u8>, e: Vec<u8> },
}

impl Oeffentlich {
    pub fn aus_cose_bytes(b: &[u8]) -> Result<Self, Abgelehnt> {
        Self::aus_cose(&cbor::lesen(b)?)
    }

    pub fn aus_cose(w: &Wert) -> Result<Self, Abgelehnt> {
        let kty = w.feld_zahl(1).and_then(Wert::als_zahl);
        let alg = w.feld_zahl(3).and_then(Wert::als_zahl);
        let b = |k| w.feld_zahl(k).and_then(Wert::als_bytes);
        match (kty, alg) {
            (Some(2), Some(-7)) => {
                let (Some(1), Some(x), Some(y)) =
                    (w.feld_zahl(-1).and_then(Wert::als_zahl), b(-2), b(-3))
                else {
                    return nein("EC2-Schlüssel unvollständig oder nicht P-256");
                };
                if x.len() != 32 || y.len() != 32 {
                    return nein("EC2-Koordinaten nicht 32 Bytes");
                }
                let mut punkt = vec![0x04];
                punkt.extend(x);
                punkt.extend(y);
                Ok(Self::Es256 { punkt })
            }
            (Some(1), Some(-8)) => {
                let (Some(6), Some(x)) = (w.feld_zahl(-1).and_then(Wert::als_zahl), b(-2)) else {
                    return nein("OKP-Schlüssel unvollständig oder nicht Ed25519");
                };
                if x.len() != 32 {
                    return nein("Ed25519-Schlüssel nicht 32 Bytes");
                }
                Ok(Self::Ed25519 { x: x.to_vec() })
            }
            (Some(3), Some(-257)) => {
                let (Some(n), Some(e)) = (b(-1), b(-2)) else {
                    return nein("RSA-Schlüssel unvollständig");
                };
                let n = n
                    .iter()
                    .skip_while(|b| **b == 0)
                    .copied()
                    .collect::<Vec<_>>();
                if !(256..=512).contains(&n.len()) || e.is_empty() || e.len() > 4 {
                    return nein("RSA-Schlüssel: 2048 bis 4096 Bit");
                }
                Ok(Self::Rs256 { n, e: e.to_vec() })
            }
            _ => nein("Verfahren nicht zugelassen (nur ES256, EdDSA, RS256)"),
        }
    }

    pub fn alg(&self) -> i32 {
        match self {
            Self::Es256 { .. } => ES256,
            Self::Ed25519 { .. } => EDDSA,
            Self::Rs256 { .. } => RS256,
        }
    }

    /// Prüft eine Signatur über `nachricht`.
    pub fn pruefen(&self, nachricht: &[u8], sig: &[u8]) -> bool {
        match self {
            Self::Es256 { punkt } => {
                UnparsedPublicKey::new(&signature::ECDSA_P256_SHA256_ASN1, punkt)
                    .verify(nachricht, sig)
                    .is_ok()
            }
            Self::Ed25519 { x } => UnparsedPublicKey::new(&signature::ED25519, x)
                .verify(nachricht, sig)
                .is_ok(),
            Self::Rs256 { n, e } => RsaPublicKeyComponents { n, e }
                .verify(&signature::RSA_PKCS1_2048_8192_SHA256, nachricht, sig)
                .is_ok(),
        }
    }
}

/// Ergebnis einer Registrierung.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Registriert {
    pub schluessel: NeuerSchluessel,
    pub zaehler: u32,
    pub hardware: bool,
    /// Format der Attestierung (`none`, `packed`, `tpm` …), nur vermerkt.
    pub attestierung: String,
}

/// Prüft eine Registrierung (§7.1).
pub fn registrierung_pruefen(
    client_data_json: &[u8],
    attestation_object: &[u8],
    challenge: &[u8],
    p: &Partei,
) -> Result<Registriert, Abgelehnt> {
    client_daten(client_data_json, "webauthn.create", challenge, p)?;
    let obj = cbor::lesen(attestation_object)?;
    let Some(fmt) = obj.feld_text("fmt").and_then(Wert::als_text) else {
        return nein("fmt fehlt");
    };
    if !fmt
        .bytes()
        .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-')
        || fmt.is_empty()
        || fmt.len() > 32
    {
        return nein("fmt ungültig");
    }
    if !matches!(obj.feld_text("attStmt"), Some(Wert::Tabelle(_))) {
        return nein("attStmt fehlt");
    }
    let Some(ad) = obj.feld_text("authData").and_then(Wert::als_bytes) else {
        return nein("authData fehlt");
    };
    let a = auth_daten(ad, p)?;
    let Some(schluessel) = a.schluessel.clone() else {
        return nein("kein Schlüssel in authData (AT fehlt)");
    };
    Ok(Registriert {
        hardware: !a.sicherbar(),
        zaehler: a.zaehler,
        schluessel,
        attestierung: fmt.to_string(),
    })
}

/// Ergebnis einer Anmeldung bzw. Bestätigung.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Angemeldet {
    pub zaehler: u32,
}

/// Prüft eine Assertion (§7.2) gegen den gespeicherten Schlüssel.
pub fn assertion_pruefen(
    client_data_json: &[u8],
    authenticator_data: &[u8],
    signatur: &[u8],
    challenge: &[u8],
    cose: &[u8],
    zaehler_alt: i64,
    p: &Partei,
) -> Result<Angemeldet, Abgelehnt> {
    client_daten(client_data_json, "webauthn.get", challenge, p)?;
    let a = auth_daten(authenticator_data, p)?;
    if a.schluessel.is_some() {
        return nein("AT bei der Anmeldung");
    }
    let k = Oeffentlich::aus_cose_bytes(cose)?;
    let mut nachricht = authenticator_data.to_vec();
    nachricht.extend(Sha256::digest(client_data_json));
    if !k.pruefen(&nachricht, signatur) {
        return nein("Signatur ungültig");
    }
    if (zaehler_alt > 0 || a.zaehler > 0) && i64::from(a.zaehler) <= zaehler_alt {
        return nein("Zähler nicht gestiegen (geklonter Schlüssel?)");
    }
    Ok(Angemeldet { zaehler: a.zaehler })
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used)]
    use super::*;
    use crate::cbor::schreiben;

    fn partei() -> Partei {
        Partei {
            rp_id: "admin.ppcshop.online".into(),
            origins: vec!["https://admin.ppcshop.online".into()],
        }
    }

    fn ad(flags: u8, rp: &str) -> Vec<u8> {
        let mut d = Sha256::digest(rp.as_bytes()).to_vec();
        d.push(flags);
        d.extend(7u32.to_be_bytes());
        d
    }

    #[test]
    fn auth_daten_regeln() {
        let p = partei();
        let a = auth_daten(&ad(0x05, "admin.ppcshop.online"), &p).unwrap();
        assert_eq!(a.zaehler, 7);
        assert!(!a.sicherbar());
        assert!(
            auth_daten(&ad(0x1d, "admin.ppcshop.online"), &p)
                .unwrap()
                .sicherbar()
        );
        for (flags, rp, warum) in [
            (0x05, "ppcshop.online", "rpIdHash"),
            (0x04, "admin.ppcshop.online", "UP"),
            (0x01, "admin.ppcshop.online", "UV"),
            (0x15, "admin.ppcshop.online", "BS ohne BE"),
            (0x45, "admin.ppcshop.online", "AT ohne Daten"),
        ] {
            assert!(auth_daten(&ad(flags, rp), &p).is_err(), "{warum}");
        }
        let mut lang = ad(0x05, "admin.ppcshop.online");
        lang.push(0);
        assert!(auth_daten(&lang, &p).is_err(), "Rest");
        assert!(auth_daten(&[0; 36], &p).is_err());
    }

    #[test]
    fn client_daten_regeln() {
        let p = partei();
        let ch = [9u8; 32];
        let gut = |typ: &str, origin: &str, co: bool| json_cd(typ, &b64::encode(&ch), origin, co);
        assert!(
            client_daten(
                &gut("webauthn.get", "https://admin.ppcshop.online", false),
                "webauthn.get",
                &ch,
                &p
            )
            .is_ok()
        );
        assert!(
            client_daten(
                &gut("webauthn.create", "https://admin.ppcshop.online", false),
                "webauthn.get",
                &ch,
                &p
            )
            .is_err()
        );
        assert!(
            client_daten(
                &gut("webauthn.get", "https://evil.example", false),
                "webauthn.get",
                &ch,
                &p
            )
            .is_err()
        );
        assert!(
            client_daten(
                &gut("webauthn.get", "https://admin.ppcshop.online", true),
                "webauthn.get",
                &ch,
                &p
            )
            .is_err()
        );
        assert!(
            client_daten(
                &gut("webauthn.get", "https://admin.ppcshop.online", false),
                "webauthn.get",
                &[8u8; 32],
                &p
            )
            .is_err()
        );
        assert!(client_daten(b"{", "webauthn.get", &ch, &p).is_err());
    }

    fn json_cd(typ: &str, ch: &str, origin: &str, co: bool) -> Vec<u8> {
        serde_json::json!({"type": typ, "challenge": ch, "origin": origin, "crossOrigin": co})
            .to_string()
            .into_bytes()
    }

    #[test]
    fn cose_schluessel() {
        let z = Wert::Zahl;
        let es = Wert::Tabelle(vec![
            (z(1), z(2)),
            (z(3), z(-7)),
            (z(-1), z(1)),
            (z(-2), Wert::Bytes(vec![1; 32])),
            (z(-3), Wert::Bytes(vec![2; 32])),
        ]);
        assert_eq!(
            Oeffentlich::aus_cose_bytes(&schreiben::bytes(&es))
                .unwrap()
                .alg(),
            ES256
        );
        let p384 = Wert::Tabelle(vec![
            (z(1), z(2)),
            (z(3), z(-7)),
            (z(-1), z(2)),
            (z(-2), Wert::Bytes(vec![1; 32])),
            (z(-3), Wert::Bytes(vec![2; 32])),
        ]);
        assert!(Oeffentlich::aus_cose(&p384).is_err());
        let rsa = Wert::Tabelle(vec![
            (z(1), z(3)),
            (z(3), z(-257)),
            (z(-1), Wert::Bytes(vec![0xc5; 256])),
            (z(-2), Wert::Bytes(vec![1, 0, 1])),
        ]);
        assert_eq!(Oeffentlich::aus_cose(&rsa).unwrap().alg(), RS256);
        let rsa_klein = Wert::Tabelle(vec![
            (z(1), z(3)),
            (z(3), z(-257)),
            (z(-1), Wert::Bytes(vec![0xc5; 128])),
            (z(-2), Wert::Bytes(vec![1, 0, 1])),
        ]);
        assert!(Oeffentlich::aus_cose(&rsa_klein).is_err(), "RSA 1024");
        let ps256 = Wert::Tabelle(vec![(z(1), z(3)), (z(3), z(-37))]);
        assert!(Oeffentlich::aus_cose(&ps256).is_err());
        // Signatur über falsche Nachricht
        let k = Oeffentlich::aus_cose(&es).unwrap();
        assert!(!k.pruefen(b"x", &[0x30, 0]));
    }

    #[test]
    fn zufaellige_auth_daten_brechen_nie() {
        let p = partei();
        let mut x: u64 = 42;
        let basis = ad(0x45, "admin.ppcshop.online");
        for _ in 0..5000 {
            let mut d = basis.clone();
            for _ in 0..(x % 120) {
                x ^= x << 13;
                x ^= x >> 7;
                x ^= x << 17;
                d.push(x as u8);
            }
            x = x.wrapping_add(0x9e37_79b9);
            let _ = auth_daten(&d, &p);
        }
    }
}
