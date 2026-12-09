//! WORM-Ablage (ShopPlan Kap. 06 Ebene 3, Kap. 40 D4, O-09).
//!
//! Siegel, Zeitstempel und später Belege werden in einen Objektspeicher mit
//! **Object Lock im Compliance-Modus** gelegt: Bis zum Ablauf der Frist kann
//! niemand, auch nicht der Inhaber des Speichers, das Objekt löschen oder die
//! Frist verkürzen. Gesprochen wird die S3-Schnittstelle (AWS Signature
//! Version 4), die eigene Objektspeicher (Zwischenlösung O-09 auf den externen
//! Servern) und spätere Anbieter gleichermaßen verstehen.
//!
//! Regeln des Clients:
//! * Nie überschreiben: Vor dem Ablegen fragt `HEAD`, ob es den Schlüssel gibt.
//!   Gleicher Inhalt → nichts zu tun (wiederholbar); anderer Inhalt → Fehler.
//! * Jede Ablage trägt `x-amz-checksum-sha256`, der Speicher prüft den Inhalt.
//! * Nach der Ablage wird mit `HEAD` geprüft, dass Modus und Frist gesetzt sind.

use hmac::{Hmac, Mac};
use ppc_netz::ureq::Agent;
use sha2::{Digest, Sha256};

type HmacSha256 = Hmac<Sha256>;

/// Fehler mit Text.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WormFehler(pub String);

impl std::fmt::Display for WormFehler {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "WORM: {}", self.0)
    }
}

impl std::error::Error for WormFehler {}

fn f(t: impl std::fmt::Display) -> WormFehler {
    WormFehler(t.to_string())
}

/// Zugang zu einem Bucket (Pfad-Stil: `<endpunkt>/<bucket>/<schluessel>`).
#[derive(Clone)]
pub struct Zugang {
    /// z. B. `https://worm.ppc.intern:9000`
    pub endpunkt: String,
    pub region: String,
    pub bucket: String,
    pub schluessel_id: String,
    pub geheimnis: String,
}

impl std::fmt::Debug for Zugang {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Zugang")
            .field("endpunkt", &self.endpunkt)
            .field("region", &self.region)
            .field("bucket", &self.bucket)
            .field("schluessel_id", &self.schluessel_id)
            .finish_non_exhaustive()
    }
}

/// Zustand eines abgelegten Objekts.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Objekt {
    pub schluessel: String,
    pub version: Option<String>,
    /// SHA-256 des Inhalts (hex), aus `x-amz-meta-ppc-sha256`.
    pub sha256: String,
    /// `COMPLIANCE` erwartet.
    pub modus: String,
    /// Aufbewahrung bis (RFC 3339).
    pub bis: String,
    /// `true`, wenn diese Ablage das Objekt neu angelegt hat.
    pub neu: bool,
}

/// Frist „bis Ende des siebenten Folgejahres“ (Kap. 06): 1. Jänner des achten Folgejahres, 00:00 UTC.
pub fn frist_bis(jahr: i16) -> String {
    format!("{:04}-01-01T00:00:00Z", jahr + 8)
}

/// Kodiert einen Pfadteil nach SigV4 (alles außer A-Z a-z 0-9 - _ . ~ und `/`).
fn uri_kodieren(s: &str) -> String {
    let mut o = String::new();
    for b in s.bytes() {
        if b.is_ascii_alphanumeric() || matches!(b, b'-' | b'_' | b'.' | b'~' | b'/') {
            o.push(char::from(b));
        } else {
            o.push_str(&format!("%{b:02X}"));
        }
    }
    o
}

fn hmac(schluessel: &[u8], daten: &str) -> Vec<u8> {
    // HMAC nimmt Schlüssel jeder Länge an.
    let mut m = <HmacSha256 as Mac>::new_from_slice(schluessel).unwrap_or_else(|_| {
        <HmacSha256 as Mac>::new_from_slice(&[0]).unwrap_or_else(|_| unreachable!())
    });
    m.update(daten.as_bytes());
    m.finalize().into_bytes().to_vec()
}

/// Signatur nach AWS Signature Version 4. `kopf` enthält alle zu signierenden
/// Köpfe (Kleinbuchstaben), mindestens `host`, `x-amz-date`, `x-amz-content-sha256`.
pub fn sigv4(
    z: &Zugang,
    methode: &str,
    pfad: &str,
    abfrage: &str,
    kopf: &[(String, String)],
    nutzlast_sha256: &str,
) -> String {
    let mut k: Vec<(String, String)> = kopf
        .iter()
        .map(|(n, w)| (n.to_ascii_lowercase(), w.trim().to_string()))
        .collect();
    k.sort();
    let kanon_kopf: String = k.iter().map(|(n, w)| format!("{n}:{w}\n")).collect();
    let signiert: Vec<&str> = k.iter().map(|(n, _)| n.as_str()).collect();
    let signiert = signiert.join(";");
    let anfrage = format!(
        "{methode}\n{}\n{abfrage}\n{kanon_kopf}\n{signiert}\n{nutzlast_sha256}",
        uri_kodieren(pfad)
    );
    let datum_zeit = k
        .iter()
        .find(|(n, _)| n == "x-amz-date")
        .map(|(_, w)| w.clone())
        .unwrap_or_default();
    let datum = datum_zeit.get(..8).unwrap_or("");
    let bereich = format!("{datum}/{}/s3/aws4_request", z.region);
    let zu_signieren = format!(
        "AWS4-HMAC-SHA256\n{datum_zeit}\n{bereich}\n{}",
        hex::encode(Sha256::digest(anfrage.as_bytes()))
    );
    let mut s = hmac(format!("AWS4{}", z.geheimnis).as_bytes(), datum);
    s = hmac(&s, &z.region);
    s = hmac(&s, "s3");
    s = hmac(&s, "aws4_request");
    let sig = hex::encode(hmac(&s, &zu_signieren));
    format!(
        "AWS4-HMAC-SHA256 Credential={}/{bereich}, SignedHeaders={signiert}, Signature={sig}",
        z.schluessel_id
    )
}

fn host(endpunkt: &str) -> Result<String, WormFehler> {
    let ohne = endpunkt
        .strip_prefix("https://")
        .or_else(|| endpunkt.strip_prefix("http://"))
        .ok_or_else(|| f("Endpunkt muss mit https:// beginnen"))?;
    Ok(ohne.split('/').next().unwrap_or("").to_string())
}

fn zeit_text(t: jiff::Timestamp) -> String {
    t.strftime("%Y%m%dT%H%M%SZ").to_string()
}

struct Antwort {
    status: u16,
    kopf: Vec<(String, String)>,
    koerper: Vec<u8>,
}

impl Antwort {
    fn kopf(&self, n: &str) -> Option<&str> {
        self.kopf
            .iter()
            .find(|(k, _)| k.eq_ignore_ascii_case(n))
            .map(|(_, w)| w.as_str())
    }
}

fn anfrage(
    agent: &Agent,
    z: &Zugang,
    methode: &str,
    objekt: &str,
    extra: &[(String, String)],
    daten: &[u8],
    jetzt: jiff::Timestamp,
) -> Result<Antwort, WormFehler> {
    let pfad = format!("/{}/{}", z.bucket, objekt);
    let nutzlast = hex::encode(Sha256::digest(daten));
    let mut kopf = vec![
        ("host".to_string(), host(&z.endpunkt)?),
        ("x-amz-date".to_string(), zeit_text(jetzt)),
        ("x-amz-content-sha256".to_string(), nutzlast.clone()),
    ];
    kopf.extend(extra.iter().cloned());
    let auth = sigv4(z, methode, &pfad, "", &kopf, &nutzlast);
    let url = format!(
        "{}{}",
        z.endpunkt.trim_end_matches('/'),
        uri_kodieren(&pfad)
    );
    let mut b = ppc_netz::ureq::http::Request::builder()
        .method(methode)
        .uri(&url);
    for (n, w) in &kopf {
        if n != "host" {
            b = b.header(n, w);
        }
    }
    b = b.header("authorization", auth);
    let req = b.body(daten.to_vec()).map_err(f)?;
    let mut a = agent.run(req).map_err(f)?;
    let status = a.status().as_u16();
    let kopf = a
        .headers()
        .iter()
        .map(|(n, w)| (n.to_string(), w.to_str().unwrap_or("").to_string()))
        .collect();
    let koerper = if methode == "HEAD" {
        Vec::new()
    } else {
        ppc_netz::koerper(&mut a, 64 << 20).map_err(f)?
    };
    Ok(Antwort {
        status,
        kopf,
        koerper,
    })
}

fn objekt_aus(schluessel: &str, a: &Antwort, neu: bool) -> Objekt {
    Objekt {
        schluessel: schluessel.to_string(),
        version: a.kopf("x-amz-version-id").map(str::to_string),
        sha256: a.kopf("x-amz-meta-ppc-sha256").unwrap_or("").to_string(),
        modus: a.kopf("x-amz-object-lock-mode").unwrap_or("").to_string(),
        bis: a
            .kopf("x-amz-object-lock-retain-until-date")
            .unwrap_or("")
            .to_string(),
        neu,
    }
}

/// Zustand eines Objekts (`HEAD`); `None`, wenn es nicht existiert.
pub fn zustand(
    agent: &Agent,
    z: &Zugang,
    schluessel: &str,
    jetzt: jiff::Timestamp,
) -> Result<Option<Objekt>, WormFehler> {
    let a = anfrage(agent, z, "HEAD", schluessel, &[], b"", jetzt)?;
    match a.status {
        200 => Ok(Some(objekt_aus(schluessel, &a, false))),
        404 => Ok(None),
        s => Err(f(format!("HEAD {schluessel}: HTTP {s}"))),
    }
}

/// Legt `daten` unter `schluessel` mit Compliance-Sperre bis `bis` ab.
/// Wiederholbar: Liegt dort schon genau dieser Inhalt, wird nichts geschrieben.
pub fn ablegen(
    agent: &Agent,
    z: &Zugang,
    schluessel: &str,
    daten: &[u8],
    bis: &str,
    jetzt: jiff::Timestamp,
) -> Result<Objekt, WormFehler> {
    let sha = Sha256::digest(daten);
    let sha_hex = hex::encode(sha);
    if let Some(o) = zustand(agent, z, schluessel, jetzt)? {
        if o.sha256 == sha_hex && o.modus == "COMPLIANCE" {
            return Ok(o);
        }
        return Err(f(format!(
            "{schluessel} liegt schon mit anderem Inhalt oder ohne Sperre im Speicher"
        )));
    }
    let extra = vec![
        ("x-amz-checksum-sha256".to_string(), ppc_netz::base64(&sha)),
        ("x-amz-meta-ppc-sha256".to_string(), sha_hex.clone()),
        (
            "x-amz-object-lock-mode".to_string(),
            "COMPLIANCE".to_string(),
        ),
        (
            "x-amz-object-lock-retain-until-date".to_string(),
            bis.to_string(),
        ),
        (
            "content-type".to_string(),
            "application/octet-stream".to_string(),
        ),
    ];
    let a = anfrage(agent, z, "PUT", schluessel, &extra, daten, jetzt)?;
    if a.status != 200 {
        return Err(f(format!(
            "PUT {schluessel}: HTTP {} {}",
            a.status,
            String::from_utf8_lossy(&a.koerper)
        )));
    }
    let mut o = zustand(agent, z, schluessel, jetzt)?
        .ok_or_else(|| f(format!("{schluessel} nach dem Ablegen nicht da")))?;
    if o.sha256 != sha_hex || o.modus != "COMPLIANCE" || o.bis.as_str() < bis {
        return Err(f(format!(
            "{schluessel}: Sperre oder Inhalt nach dem Ablegen falsch ({} bis {})",
            o.modus, o.bis
        )));
    }
    o.neu = true;
    Ok(o)
}

/// Liest ein Objekt und prüft den Inhalt gegen den abgelegten Hash.
pub fn lesen(
    agent: &Agent,
    z: &Zugang,
    schluessel: &str,
    jetzt: jiff::Timestamp,
) -> Result<Vec<u8>, WormFehler> {
    let a = anfrage(agent, z, "GET", schluessel, &[], b"", jetzt)?;
    if a.status != 200 {
        return Err(f(format!("GET {schluessel}: HTTP {}", a.status)));
    }
    let soll = a.kopf("x-amz-meta-ppc-sha256").unwrap_or("");
    if hex::encode(Sha256::digest(&a.koerper)) != soll {
        return Err(f(format!("{schluessel}: Inhalt passt nicht zum Hash")));
    }
    Ok(a.koerper)
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used)]
    use super::*;

    /// Beispiel „GET Object“ aus der AWS-Dokumentation zu Signature Version 4
    /// (examplebucket, 24.5.2013).
    #[test]
    fn sigv4_beispiel_der_aws_doku() {
        let z = Zugang {
            endpunkt: "https://examplebucket.s3.amazonaws.com".into(),
            region: "us-east-1".into(),
            bucket: String::new(),
            schluessel_id: "AKIAIOSFODNN7EXAMPLE".into(),
            geheimnis: "wJalrXUtnFEMI/K7MDENG/bPxRfiCYEXAMPLEKEY".into(),
        };
        let leer = "e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855";
        let kopf = vec![
            (
                "host".to_string(),
                "examplebucket.s3.amazonaws.com".to_string(),
            ),
            ("range".to_string(), "bytes=0-9".to_string()),
            ("x-amz-content-sha256".to_string(), leer.to_string()),
            ("x-amz-date".to_string(), "20130524T000000Z".to_string()),
        ];
        let a = sigv4(&z, "GET", "/test.txt", "", &kopf, leer);
        assert_eq!(
            a,
            "AWS4-HMAC-SHA256 Credential=AKIAIOSFODNN7EXAMPLE/20130524/us-east-1/s3/aws4_request, \
             SignedHeaders=host;range;x-amz-content-sha256;x-amz-date, \
             Signature=f0e8bdb87c964420e857bd35b5d6ed310bd44f0170aba48dd91039c6036bdb41"
        );
    }

    #[test]
    fn frist_und_kodierung() {
        assert_eq!(frist_bis(2027), "2035-01-01T00:00:00Z");
        assert_eq!(uri_kodieren("/b/siegel 1.json"), "/b/siegel%201.json");
        assert!(host("ftp://x").is_err());
        assert_eq!(host("https://worm:9000/").unwrap(), "worm:9000");
    }
}
