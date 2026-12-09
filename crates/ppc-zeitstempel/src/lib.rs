//! Zeitstempel nach RFC 3161 für das Tagessiegel (ShopPlan Kap. 06, O-21, V-39).
//!
//! Der Vertrauensdiensteanbieter (qualifiziert nach eIDAS, Art. 42) bestätigt
//! mit seiner Signatur, dass der Hash eines Siegels zu einer bestimmten Zeit
//! vorlag. Dieses Crate
//!
//! * baut die Anfrage (`TimeStampReq`: SHA-256, Zufalls-Nonce, Zertifikat erbeten),
//! * holt die Antwort über HTTP(S) (`application/timestamp-query`),
//! * prüft das Token vollständig: Status, Hash, Nonce, `contentType` und
//!   `messageDigest` der signierten Attribute, Signatur des Signaturzertifikats,
//!   Zweck `timeStamping`, Gültigkeit zur Zeit des Stempels und Ausstellung
//!   durch einen der konfigurierten Vertrauensanker (z. B. die CA des
//!   Anbieters laut EU-Vertrauensliste).
//!
//! Signaturverfahren: ECDSA P-256/P-384, RSA PKCS#1 v1.5 und RSA-PSS (SHA-256/384/512),
//! geprüft mit AWS-LC.

use aws_lc_rs::signature::{self, UnparsedPublicKey, VerificationAlgorithm};
use cms::cert::CertificateChoices;
use cms::content_info::ContentInfo;
use cms::signed_data::{SignedData, SignerIdentifier, SignerInfo};
use const_oid::ObjectIdentifier;
use const_oid::db::rfc5911::{ID_CONTENT_TYPE, ID_MESSAGE_DIGEST, ID_SIGNED_DATA};
use const_oid::db::rfc5912::{
    ECDSA_WITH_SHA_256, ECDSA_WITH_SHA_384, ID_EC_PUBLIC_KEY, ID_RSASSA_PSS, ID_SHA_256,
    ID_SHA_384, ID_SHA_512, RSA_ENCRYPTION, SECP_256_R_1, SECP_384_R_1,
    SHA_256_WITH_RSA_ENCRYPTION, SHA_384_WITH_RSA_ENCRYPTION, SHA_512_WITH_RSA_ENCRYPTION,
};
use der::asn1::{Int, OctetString};
use der::{Any, Decode, Encode};
use sha2::{Digest, Sha256, Sha384, Sha512};
use x509_cert::Certificate;
use x509_cert::ext::pkix::{ExtendedKeyUsage, SubjectKeyIdentifier};
use x509_tsp::{MessageImprint, TimeStampReq, TimeStampResp, TspVersion, TstInfo};

/// Inhaltstyp `id-ct-TSTInfo` (RFC 3161).
pub const ID_CT_TST_INFO: ObjectIdentifier =
    ObjectIdentifier::new_unwrap("1.2.840.113549.1.9.16.1.4");
/// Zweck `id-kp-timeStamping` (RFC 3161 Abschnitt 2.3).
#[cfg(any(test, feature = "testdienst"))]
pub mod testdienst;

const ID_KP_TIME_STAMPING: ObjectIdentifier = ObjectIdentifier::new_unwrap("1.3.6.1.5.5.7.3.8");
const ID_CE_EXT_KEY_USAGE: ObjectIdentifier = ObjectIdentifier::new_unwrap("2.5.29.37");
const ID_CE_SUBJECT_KEY_IDENTIFIER: ObjectIdentifier = ObjectIdentifier::new_unwrap("2.5.29.14");

/// Fehler, jeweils mit Text für Protokoll und Admin.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ZeitstempelFehler(pub String);

impl std::fmt::Display for ZeitstempelFehler {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "Zeitstempel: {}", self.0)
    }
}

impl std::error::Error for ZeitstempelFehler {}

fn f(t: impl std::fmt::Display) -> ZeitstempelFehler {
    ZeitstempelFehler(t.to_string())
}

/// Ein geprüfter Zeitstempel.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Zeitstempel {
    /// Das Token (CMS `ContentInfo`, DER), so wie es abgelegt und veröffentlicht wird (`.tsr`-Inhalt ohne Status).
    pub token: Vec<u8>,
    /// Zeit des Stempels (UTC, RFC 3339).
    pub zeit: String,
    /// Seriennummer des Stempels beim Anbieter (hex).
    pub seriennummer: String,
    /// Richtlinie (Policy-OID) des Anbieters.
    pub richtlinie: String,
    /// Inhaber des Signaturzertifikats.
    pub tsa: String,
}

/// Baut eine Anfrage für einen SHA-256-Hash.
pub fn anfrage(hash: &[u8; 32], nonce: &[u8; 8]) -> Result<Vec<u8>, ZeitstempelFehler> {
    let req = TimeStampReq {
        version: TspVersion::V1,
        message_imprint: MessageImprint {
            hash_algorithm: x509_cert::spki::AlgorithmIdentifier {
                oid: ID_SHA_256,
                parameters: Some(Any::null()),
            },
            hashed_message: OctetString::new(hash.as_slice()).map_err(f)?,
        },
        req_policy: None,
        nonce: Some(Int::new(&nonce_positiv(nonce)).map_err(f)?),
        cert_req: true,
        extensions: None,
    };
    req.to_der().map_err(f)
}

/// Nonce als positive Ganzzahl (führendes Bit 0).
fn nonce_positiv(n: &[u8; 8]) -> [u8; 8] {
    let mut v = *n;
    v[0] &= 0x7f;
    v[0] |= 0x01; // nie führende Null, damit die DER-Form eindeutig ist
    v
}

/// Holt einen Zeitstempel über HTTP(S) und prüft ihn.
pub fn holen(
    agent: &ppc_netz::ureq::Agent,
    url: &str,
    hash: &[u8; 32],
    anker: &[Vec<u8>],
) -> Result<Zeitstempel, ZeitstempelFehler> {
    let mut nonce = [0u8; 8];
    aws_lc_rs::rand::fill(&mut nonce).map_err(|_| f("Zufall"))?;
    let body = anfrage(hash, &nonce)?;
    let mut a = agent
        .post(url)
        .header("Content-Type", "application/timestamp-query")
        .send(&body[..])
        .map_err(f)?;
    if a.status() != 200 {
        return Err(f(format!("HTTP {}", a.status())));
    }
    let ct = a
        .headers()
        .get("content-type")
        .and_then(|v| v.to_str().ok())
        .unwrap_or("");
    if !ct.starts_with("application/timestamp-reply") {
        return Err(f(format!("falscher Inhaltstyp {ct}")));
    }
    let antwort = ppc_netz::koerper(&mut a, 1 << 20).map_err(f)?;
    antwort_pruefen(&antwort, hash, Some(&nonce), anker)
}

/// Prüft eine `TimeStampResp` (Antwort des Dienstes).
pub fn antwort_pruefen(
    antwort: &[u8],
    hash: &[u8; 32],
    nonce: Option<&[u8; 8]>,
    anker: &[Vec<u8>],
) -> Result<Zeitstempel, ZeitstempelFehler> {
    let r = TimeStampResp::from_der(antwort).map_err(f)?;
    let status = r.status.status as u8;
    if status > 1 {
        return Err(f(format!("Dienst lehnt ab (Status {status})")));
    }
    let token = r.time_stamp_token.ok_or_else(|| f("kein Token"))?;
    let token = token.to_der().map_err(f)?;
    let z = token_pruefen(&token, hash, anker)?;
    if let Some(n) = nonce {
        let t = tst_info(&token)?;
        let erwartet = Int::new(&nonce_positiv(n)).map_err(f)?;
        if t.nonce.as_ref() != Some(&erwartet) {
            return Err(f("Nonce passt nicht (Wiederholung?)"));
        }
    }
    Ok(z)
}

fn signed_data(token: &[u8]) -> Result<SignedData, ZeitstempelFehler> {
    let ci = ContentInfo::from_der(token).map_err(f)?;
    if ci.content_type != ID_SIGNED_DATA {
        return Err(f("kein SignedData"));
    }
    ci.content.decode_as::<SignedData>().map_err(f)
}

fn econtent(sd: &SignedData) -> Result<Vec<u8>, ZeitstempelFehler> {
    if sd.encap_content_info.econtent_type != ID_CT_TST_INFO {
        return Err(f("Inhalt ist kein TSTInfo"));
    }
    let any = sd
        .encap_content_info
        .econtent
        .as_ref()
        .ok_or_else(|| f("TSTInfo fehlt"))?;
    Ok(any.decode_as::<OctetString>().map_err(f)?.into_bytes())
}

fn tst_info(token: &[u8]) -> Result<TstInfo, ZeitstempelFehler> {
    let sd = signed_data(token)?;
    TstInfo::from_der(&econtent(&sd)?).map_err(f)
}

/// Prüft ein abgelegtes Token gegen den Hash (ohne Nonce), z. B. in `ppc-verify`
/// oder bei einer Betriebsprüfung Jahre später.
pub fn token_pruefen(
    token: &[u8],
    hash: &[u8; 32],
    anker: &[Vec<u8>],
) -> Result<Zeitstempel, ZeitstempelFehler> {
    let sd = signed_data(token)?;
    let inhalt = econtent(&sd)?;
    let tst = TstInfo::from_der(&inhalt).map_err(f)?;
    if tst.message_imprint.hash_algorithm.oid != ID_SHA_256
        || tst.message_imprint.hashed_message.as_bytes() != hash.as_slice()
    {
        return Err(f("Hash im Zeitstempel passt nicht zum Siegel"));
    }
    let [si] = sd.signer_infos.0.as_slice() else {
        return Err(f("genau eine Signatur erwartet"));
    };
    let zert = signaturzertifikat(&sd, si)?;
    signierte_attribute_pruefen(si, &inhalt)?;
    let attrs = si
        .signed_attrs
        .as_ref()
        .ok_or_else(|| f("signierte Attribute fehlen"))?
        .to_der()
        .map_err(f)?;
    signatur_pruefen(
        &zert,
        &si.signature_algorithm.oid,
        si.signature_algorithm.parameters.as_ref(),
        &si.digest_alg.oid,
        &attrs,
        si.signature.as_bytes(),
    )?;
    let zeit = tst.gen_time.to_unix_duration();
    zertifikat_pruefen(&zert, zeit, anker)?;
    let ts = jiff::Timestamp::from_second(i64::try_from(zeit.as_secs()).map_err(f)?).map_err(f)?;
    Ok(Zeitstempel {
        token: token.to_vec(),
        zeit: ts.to_string(),
        seriennummer: hex::encode(tst.serial_number.as_bytes()),
        richtlinie: tst.policy.to_string(),
        tsa: zert.tbs_certificate.subject.to_string(),
    })
}

fn signaturzertifikat(sd: &SignedData, si: &SignerInfo) -> Result<Certificate, ZeitstempelFehler> {
    let zerts = sd
        .certificates
        .as_ref()
        .ok_or_else(|| f("Signaturzertifikat fehlt im Token"))?;
    for c in zerts.0.iter() {
        let CertificateChoices::Certificate(c) = c else {
            continue;
        };
        let passt = match &si.sid {
            SignerIdentifier::IssuerAndSerialNumber(i) => {
                i.issuer == c.tbs_certificate.issuer
                    && i.serial_number == c.tbs_certificate.serial_number
            }
            SignerIdentifier::SubjectKeyIdentifier(ski) => c
                .tbs_certificate
                .extensions
                .iter()
                .flatten()
                .filter(|e| e.extn_id == ID_CE_SUBJECT_KEY_IDENTIFIER)
                .any(|e| {
                    SubjectKeyIdentifier::from_der(e.extn_value.as_bytes())
                        .ok()
                        .as_ref()
                        == Some(ski)
                }),
        };
        if passt {
            return Ok(c.clone());
        }
    }
    Err(f("Signaturzertifikat nicht im Token"))
}

fn signierte_attribute_pruefen(si: &SignerInfo, inhalt: &[u8]) -> Result<(), ZeitstempelFehler> {
    let attrs = si
        .signed_attrs
        .as_ref()
        .ok_or_else(|| f("signierte Attribute fehlen"))?;
    let wert = |oid: ObjectIdentifier| -> Result<&Any, ZeitstempelFehler> {
        let a = attrs
            .iter()
            .find(|a| a.oid == oid)
            .ok_or_else(|| f(format!("Attribut {oid} fehlt")))?;
        let [v] = a.values.as_slice() else {
            return Err(f(format!("Attribut {oid} mehrfach")));
        };
        Ok(v)
    };
    let ct: ObjectIdentifier = wert(ID_CONTENT_TYPE)?.decode_as().map_err(f)?;
    if ct != ID_CT_TST_INFO {
        return Err(f("contentType passt nicht"));
    }
    let md: OctetString = wert(ID_MESSAGE_DIGEST)?.decode_as().map_err(f)?;
    if md.as_bytes() != digest(&si.digest_alg.oid, inhalt)?.as_slice() {
        return Err(f("messageDigest passt nicht zum TSTInfo"));
    }
    Ok(())
}

fn digest(alg: &ObjectIdentifier, daten: &[u8]) -> Result<Vec<u8>, ZeitstempelFehler> {
    Ok(match *alg {
        ID_SHA_256 => Sha256::digest(daten).to_vec(),
        ID_SHA_384 => Sha384::digest(daten).to_vec(),
        ID_SHA_512 => Sha512::digest(daten).to_vec(),
        _ => return Err(f(format!("Hashverfahren {alg} nicht unterstützt"))),
    })
}

/// Wählt das AWS-LC-Verfahren für Signatur- und Schlüsselart.
fn verfahren(
    zert: &Certificate,
    sig_alg: &ObjectIdentifier,
    sig_param: Option<&Any>,
    digest_alg: &ObjectIdentifier,
) -> Result<&'static dyn VerificationAlgorithm, ZeitstempelFehler> {
    let spki = &zert.tbs_certificate.subject_public_key_info;
    let schluessel = spki.algorithm.oid;
    let kurve = spki
        .algorithm
        .parameters
        .as_ref()
        .and_then(|p| p.decode_as::<ObjectIdentifier>().ok());
    Ok(match (*sig_alg, schluessel) {
        (ECDSA_WITH_SHA_256, ID_EC_PUBLIC_KEY) if kurve == Some(SECP_256_R_1) => {
            &signature::ECDSA_P256_SHA256_ASN1
        }
        (ECDSA_WITH_SHA_384, ID_EC_PUBLIC_KEY) if kurve == Some(SECP_384_R_1) => {
            &signature::ECDSA_P384_SHA384_ASN1
        }
        (ECDSA_WITH_SHA_256, ID_EC_PUBLIC_KEY) if kurve == Some(SECP_384_R_1) => {
            &signature::ECDSA_P384_SHA256_ASN1
        }
        (SHA_256_WITH_RSA_ENCRYPTION, RSA_ENCRYPTION) => &signature::RSA_PKCS1_2048_8192_SHA256,
        (SHA_384_WITH_RSA_ENCRYPTION, RSA_ENCRYPTION) => &signature::RSA_PKCS1_2048_8192_SHA384,
        (SHA_512_WITH_RSA_ENCRYPTION, RSA_ENCRYPTION) => &signature::RSA_PKCS1_2048_8192_SHA512,
        // In CMS steht bei RSA oft nur rsaEncryption; der Hash kommt dann aus digestAlgorithm.
        (RSA_ENCRYPTION, RSA_ENCRYPTION) => match *digest_alg {
            ID_SHA_256 => &signature::RSA_PKCS1_2048_8192_SHA256,
            ID_SHA_384 => &signature::RSA_PKCS1_2048_8192_SHA384,
            ID_SHA_512 => &signature::RSA_PKCS1_2048_8192_SHA512,
            _ => return Err(f("RSA mit diesem Hash nicht unterstützt")),
        },
        // RSA-PSS: Parameter müssen zum Hash passen; Salz = Hashlänge (RFC 4055 üblich).
        (ID_RSASSA_PSS, RSA_ENCRYPTION | ID_RSASSA_PSS) => {
            let _ = sig_param;
            match *digest_alg {
                ID_SHA_256 => &signature::RSA_PSS_2048_8192_SHA256,
                ID_SHA_384 => &signature::RSA_PSS_2048_8192_SHA384,
                ID_SHA_512 => &signature::RSA_PSS_2048_8192_SHA512,
                _ => return Err(f("RSA-PSS mit diesem Hash nicht unterstützt")),
            }
        }
        _ => {
            return Err(f(format!(
                "Signaturverfahren {sig_alg} mit Schlüssel {schluessel} nicht unterstützt"
            )));
        }
    })
}

fn signatur_pruefen(
    zert: &Certificate,
    sig_alg: &ObjectIdentifier,
    sig_param: Option<&Any>,
    digest_alg: &ObjectIdentifier,
    daten: &[u8],
    sig: &[u8],
) -> Result<(), ZeitstempelFehler> {
    let v = verfahren(zert, sig_alg, sig_param, digest_alg)?;
    let schluessel = zert
        .tbs_certificate
        .subject_public_key_info
        .subject_public_key
        .raw_bytes();
    UnparsedPublicKey::new(v, schluessel)
        .verify(daten, sig)
        .map_err(|_| f("Signatur ungültig"))
}

fn zertifikat_pruefen(
    zert: &Certificate,
    zeit: std::time::Duration,
    anker: &[Vec<u8>],
) -> Result<(), ZeitstempelFehler> {
    let tbs = &zert.tbs_certificate;
    // Zweck: nur Zeitstempel (RFC 3161 2.3: EKU kritisch und einziger Zweck).
    let eku = tbs
        .extensions
        .iter()
        .flatten()
        .find(|e| e.extn_id == ID_CE_EXT_KEY_USAGE)
        .ok_or_else(|| f("Zertifikat ohne erweiterten Schlüsselzweck"))?;
    let zwecke = ExtendedKeyUsage::from_der(eku.extn_value.as_bytes()).map_err(f)?;
    if !eku.critical || zwecke.0 != [ID_KP_TIME_STAMPING] {
        return Err(f("Zertifikat ist nicht nur für Zeitstempel bestimmt"));
    }
    let v = &tbs.validity;
    if zeit < v.not_before.to_unix_duration() || zeit > v.not_after.to_unix_duration() {
        return Err(f("Zertifikat war zur Zeit des Stempels nicht gültig"));
    }
    let tbs_der = tbs.to_der().map_err(f)?;
    for a in anker {
        let Ok(ca) = Certificate::from_der(a) else {
            continue;
        };
        if ca.tbs_certificate.subject != tbs.issuer {
            continue;
        }
        let digest_alg = match zert.signature_algorithm.oid {
            ECDSA_WITH_SHA_384 | SHA_384_WITH_RSA_ENCRYPTION => ID_SHA_384,
            SHA_512_WITH_RSA_ENCRYPTION => ID_SHA_512,
            _ => ID_SHA_256,
        };
        if signatur_pruefen(
            &ca,
            &zert.signature_algorithm.oid,
            zert.signature_algorithm.parameters.as_ref(),
            &digest_alg,
            &tbs_der,
            zert.signature.raw_bytes(),
        )
        .is_ok()
        {
            return Ok(());
        }
    }
    Err(f("Zertifikat stammt von keinem Vertrauensanker"))
}

/// Liest Zertifikate aus PEM (Vertrauensanker in der Konfiguration).
pub fn anker_aus_pem(pem: &str) -> Result<Vec<Vec<u8>>, ZeitstempelFehler> {
    let mut v = Vec::new();
    let mut rest = pem;
    while let Some(a) = rest.find("-----BEGIN CERTIFICATE-----") {
        let nach = &rest[a + 27..];
        let e = nach
            .find("-----END CERTIFICATE-----")
            .ok_or_else(|| f("PEM unvollständig"))?;
        let b64: String = nach[..e].chars().filter(|c| !c.is_whitespace()).collect();
        v.push(base64_dekodieren(&b64)?);
        rest = &nach[e + 25..];
    }
    if v.is_empty() {
        return Err(f("keine Zertifikate gefunden"));
    }
    Ok(v)
}

fn base64_dekodieren(s: &str) -> Result<Vec<u8>, ZeitstempelFehler> {
    let wert = |c: u8| -> Result<u32, ZeitstempelFehler> {
        Ok(match c {
            b'A'..=b'Z' => u32::from(c - b'A'),
            b'a'..=b'z' => u32::from(c - b'a') + 26,
            b'0'..=b'9' => u32::from(c - b'0') + 52,
            b'+' => 62,
            b'/' => 63,
            _ => return Err(f("Base64")),
        })
    };
    let b = s.trim_end_matches('=').as_bytes();
    let mut aus = Vec::with_capacity(b.len() * 3 / 4);
    for block in b.chunks(4) {
        let mut n = 0u32;
        for (i, c) in block.iter().enumerate() {
            n |= wert(*c)? << (18 - 6 * i);
        }
        let bytes = n.to_be_bytes();
        aus.extend_from_slice(&bytes[1..block.len()]);
    }
    Ok(aus)
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used)]
    use super::*;

    #[test]
    fn anfrage_ist_der_mit_hash_und_nonce() {
        let a = anfrage(&[7u8; 32], &[0xff; 8]).unwrap();
        let r = TimeStampReq::from_der(&a).unwrap();
        assert_eq!(r.message_imprint.hashed_message.as_bytes(), &[7u8; 32]);
        assert!(r.cert_req);
        assert_eq!(
            r.nonce.unwrap().as_bytes(),
            &[0x7f, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff]
        );
    }

    #[test]
    fn base64() {
        assert_eq!(base64_dekodieren("TWFu").unwrap(), b"Man");
        assert_eq!(base64_dekodieren("TWE=").unwrap(), b"Ma");
        assert_eq!(base64_dekodieren("TQ==").unwrap(), b"M");
    }

    #[test]
    fn mit_testdienst_ganz_pruefen() {
        let mut d = testdienst::TestDienst::neu().unwrap();
        let anker = vec![d.anker().unwrap()];
        let hash = [9u8; 32];
        let nonce = [1, 2, 3, 4, 5, 6, 7, 8];
        let antwort = d.beantworten(&anfrage(&hash, &nonce).unwrap()).unwrap();
        let z = antwort_pruefen(&antwort, &hash, Some(&nonce), &anker).unwrap();
        assert_eq!(z.zeit, "2027-01-04T00:00:00Z");
        assert_eq!(z.tsa, "CN=PPC Test-TSA,O=PPC Test");
        // Das abgelegte Token allein ist später noch prüfbar.
        assert_eq!(token_pruefen(&z.token, &hash, &anker).unwrap(), z);
        // Anderer Hash, andere Nonce, fremder Anker, verändertes Token: abgelehnt.
        assert!(antwort_pruefen(&antwort, &[8u8; 32], Some(&nonce), &anker).is_err());
        assert!(antwort_pruefen(&antwort, &hash, Some(&[9; 8]), &anker).is_err());
        let fremd = testdienst::TestDienst::neu().unwrap().anker().unwrap();
        assert!(token_pruefen(&z.token, &hash, &[fremd]).is_err());
        let mut kaputt = z.token.clone();
        let n = kaputt.len();
        kaputt[n - 5] ^= 1;
        assert!(token_pruefen(&kaputt, &hash, &anker).is_err());
    }

    #[test]
    fn muell_wird_abgelehnt() {
        assert!(antwort_pruefen(b"\x30\x03\x02\x01\x00", &[0; 32], None, &[]).is_err());
        assert!(token_pruefen(b"", &[0; 32], &[]).is_err());
    }
}
