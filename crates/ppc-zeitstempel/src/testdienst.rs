//! Kleiner Zeitstempeldienst für Tests (ECDSA P-256 mit AWS-LC). Nicht für den
//! Betrieb: Schlüssel liegen im Speicher und werden bei jedem Start neu erzeugt.
//! Der Simulator in ShopTest (`tsa-sim`) ist unabhängig davon mit RustCrypto
//! gebaut; beide gegeneinander zu prüfen ist der eigentliche Test.

use aws_lc_rs::rand::SystemRandom;
use aws_lc_rs::signature::{ECDSA_P256_SHA256_ASN1_SIGNING, EcdsaKeyPair, KeyPair};
use cms::cert::{CertificateChoices, IssuerAndSerialNumber};
use cms::content_info::{CmsVersion, ContentInfo};
use cms::signed_data::{
    CertificateSet, EncapsulatedContentInfo, SignedData, SignerIdentifier, SignerInfo, SignerInfos,
};
use const_oid::db::rfc5911::{ID_CONTENT_TYPE, ID_MESSAGE_DIGEST, ID_SIGNED_DATA};
use const_oid::db::rfc5912::{ECDSA_WITH_SHA_256, ID_EC_PUBLIC_KEY, ID_SHA_256, SECP_256_R_1};
use der::asn1::{BitString, GeneralizedTime, Int, OctetString, SetOfVec};
use der::{Any, Decode, Encode};
use sha2::{Digest, Sha256};
use std::str::FromStr;
use std::time::Duration;
use x509_cert::attr::Attribute;
use x509_cert::certificate::{Certificate, TbsCertificate, Version};
use x509_cert::ext::Extension;
use x509_cert::ext::pkix::ExtendedKeyUsage;
use x509_cert::name::Name;
use x509_cert::serial_number::SerialNumber;
use x509_cert::spki::{AlgorithmIdentifierOwned, SubjectPublicKeyInfoOwned};
use x509_cert::time::{Time, Validity};
use x509_tsp::{TimeStampReq, TimeStampResp, TspVersion, TstInfo};

use crate::{ID_CT_TST_INFO, ZeitstempelFehler, f};

fn ecdsa_alg() -> AlgorithmIdentifierOwned {
    AlgorithmIdentifierOwned {
        oid: ECDSA_WITH_SHA_256,
        parameters: None,
    }
}

fn spki(k: &EcdsaKeyPair) -> Result<SubjectPublicKeyInfoOwned, ZeitstempelFehler> {
    Ok(SubjectPublicKeyInfoOwned {
        algorithm: AlgorithmIdentifierOwned {
            oid: ID_EC_PUBLIC_KEY,
            parameters: Some(Any::encode_from(&SECP_256_R_1).map_err(f)?),
        },
        subject_public_key: BitString::from_bytes(k.public_key().as_ref()).map_err(f)?,
    })
}

fn zeit(s: u64) -> Result<Time, ZeitstempelFehler> {
    Ok(Time::GeneralTime(
        GeneralizedTime::from_unix_duration(Duration::from_secs(s)).map_err(f)?,
    ))
}

fn zertifikat(
    seriell: u8,
    aussteller: &Name,
    inhaber: &Name,
    schluessel: &EcdsaKeyPair,
    signierer: &EcdsaKeyPair,
    tsa: bool,
    gueltig: (u64, u64),
) -> Result<Certificate, ZeitstempelFehler> {
    let mut ext = Vec::new();
    if tsa {
        ext.push(Extension {
            extn_id: const_oid::ObjectIdentifier::new_unwrap("2.5.29.37"),
            critical: true,
            extn_value: OctetString::new(
                ExtendedKeyUsage(vec![const_oid::ObjectIdentifier::new_unwrap(
                    "1.3.6.1.5.5.7.3.8",
                )])
                .to_der()
                .map_err(f)?,
            )
            .map_err(f)?,
        });
    }
    let tbs = TbsCertificate {
        version: Version::V3,
        serial_number: SerialNumber::new(&[seriell]).map_err(f)?,
        signature: ecdsa_alg(),
        issuer: aussteller.clone(),
        validity: Validity {
            not_before: zeit(gueltig.0)?,
            not_after: zeit(gueltig.1)?,
        },
        subject: inhaber.clone(),
        subject_public_key_info: spki(schluessel)?,
        issuer_unique_id: None,
        subject_unique_id: None,
        extensions: (!ext.is_empty()).then_some(ext),
    };
    let sig = signierer
        .sign(&SystemRandom::new(), &tbs.to_der().map_err(f)?)
        .map_err(|_| f("signieren"))?;
    Ok(Certificate {
        tbs_certificate: tbs,
        signature_algorithm: ecdsa_alg(),
        signature: BitString::from_bytes(sig.as_ref()).map_err(f)?,
    })
}

/// Kanonische DER-Bytes einer positiven Ganzzahl.
fn ganzzahl(n: u64) -> Vec<u8> {
    let b = n.to_be_bytes();
    let start = b.iter().position(|x| *x != 0).unwrap_or(7);
    let mut v = b[start..].to_vec();
    if v[0] & 0x80 != 0 {
        v.insert(0, 0);
    }
    v
}

/// Test-Zeitstempeldienst mit eigener Wurzel-CA.
#[derive(Debug)]
pub struct TestDienst {
    ca_zert: Certificate,
    tsa_zert: Certificate,
    tsa: EcdsaKeyPair,
    /// Zeit der Stempel (Unix-Sekunden).
    pub jetzt: u64,
    seriell: u64,
}

impl TestDienst {
    /// Neue CA und TSA, gültig 2026 bis 2036.
    pub fn neu() -> Result<Self, ZeitstempelFehler> {
        let rng = SystemRandom::new();
        let neu_schluessel = || -> Result<EcdsaKeyPair, ZeitstempelFehler> {
            let p = EcdsaKeyPair::generate_pkcs8(&ECDSA_P256_SHA256_ASN1_SIGNING, &rng)
                .map_err(|_| f("Schlüssel"))?;
            EcdsaKeyPair::from_pkcs8(&ECDSA_P256_SHA256_ASN1_SIGNING, p.as_ref())
                .map_err(|_| f("Schlüssel"))
        };
        let ca = neu_schluessel()?;
        let tsa = neu_schluessel()?;
        let ca_name = Name::from_str("CN=PPC Test-Zeitstempel-CA,O=PPC Test").map_err(f)?;
        let tsa_name = Name::from_str("CN=PPC Test-TSA,O=PPC Test").map_err(f)?;
        let gueltig = (1_767_225_600, 2_082_758_400); // 2026-01-01 bis 2036-01-01
        let ca_zert = zertifikat(1, &ca_name, &ca_name, &ca, &ca, false, gueltig)?;
        let tsa_zert = zertifikat(2, &ca_name, &tsa_name, &tsa, &ca, true, gueltig)?;
        Ok(Self {
            ca_zert,
            tsa_zert,
            tsa,
            jetzt: 1_799_020_800, // 2027-01-04
            seriell: 0,
        })
    }

    /// Wurzelzertifikat (DER) als Vertrauensanker.
    pub fn anker(&self) -> Result<Vec<u8>, ZeitstempelFehler> {
        self.ca_zert.to_der().map_err(f)
    }

    /// Beantwortet eine `TimeStampReq` (DER) mit einer `TimeStampResp` (DER).
    pub fn beantworten(&mut self, anfrage: &[u8]) -> Result<Vec<u8>, ZeitstempelFehler> {
        let req = TimeStampReq::from_der(anfrage).map_err(f)?;
        self.seriell += 1;
        let tst = TstInfo {
            version: TspVersion::V1,
            policy: const_oid::ObjectIdentifier::new_unwrap("1.3.6.1.4.1.99999.1.1"),
            message_imprint: req.message_imprint,
            serial_number: Int::new(&ganzzahl(self.seriell)).map_err(f)?,
            gen_time: GeneralizedTime::from_unix_duration(Duration::from_secs(self.jetzt))
                .map_err(f)?,
            accuracy: None,
            ordering: false,
            nonce: req.nonce,
            tsa: None,
            extensions: None,
        };
        let inhalt = tst.to_der().map_err(f)?;
        let attr = |oid, wert: Any| -> Result<Attribute, ZeitstempelFehler> {
            Ok(Attribute {
                oid,
                values: SetOfVec::try_from(vec![wert]).map_err(f)?,
            })
        };
        let attrs: SetOfVec<Attribute> = SetOfVec::try_from(vec![
            attr(
                ID_CONTENT_TYPE,
                Any::encode_from(&ID_CT_TST_INFO).map_err(f)?,
            )?,
            attr(
                ID_MESSAGE_DIGEST,
                Any::encode_from(&OctetString::new(Sha256::digest(&inhalt).to_vec()).map_err(f)?)
                    .map_err(f)?,
            )?,
        ])
        .map_err(f)?;
        let sig = self
            .tsa
            .sign(&SystemRandom::new(), &attrs.to_der().map_err(f)?)
            .map_err(|_| f("signieren"))?;
        let si = SignerInfo {
            version: CmsVersion::V1,
            sid: SignerIdentifier::IssuerAndSerialNumber(IssuerAndSerialNumber {
                issuer: self.tsa_zert.tbs_certificate.issuer.clone(),
                serial_number: self.tsa_zert.tbs_certificate.serial_number.clone(),
            }),
            digest_alg: AlgorithmIdentifierOwned {
                oid: ID_SHA_256,
                parameters: None,
            },
            signed_attrs: Some(attrs),
            signature_algorithm: ecdsa_alg(),
            signature: OctetString::new(sig.as_ref()).map_err(f)?,
            unsigned_attrs: None,
        };
        let sd = SignedData {
            version: CmsVersion::V3,
            digest_algorithms: SetOfVec::try_from(vec![AlgorithmIdentifierOwned {
                oid: ID_SHA_256,
                parameters: None,
            }])
            .map_err(f)?,
            encap_content_info: EncapsulatedContentInfo {
                econtent_type: ID_CT_TST_INFO,
                econtent: Some(Any::encode_from(&OctetString::new(inhalt).map_err(f)?).map_err(f)?),
            },
            certificates: Some(CertificateSet(
                SetOfVec::try_from(vec![CertificateChoices::Certificate(self.tsa_zert.clone())])
                    .map_err(f)?,
            )),
            crls: None,
            signer_infos: SignerInfos(SetOfVec::try_from(vec![si]).map_err(f)?),
        };
        let token = ContentInfo {
            content_type: ID_SIGNED_DATA,
            content: Any::encode_from(&sd).map_err(f)?,
        };
        TimeStampResp {
            status: cmpv2::status::PkiStatusInfo {
                status: cmpv2::status::PkiStatus::Accepted,
                status_string: None,
                fail_info: None,
            },
            time_stamp_token: Some(token),
        }
        .to_der()
        .map_err(f)
    }
}
