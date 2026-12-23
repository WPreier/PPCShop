// Co-author: OpenAI Codex
//! HTTP routing, WebAuthn and authorization.
//! Each successful request commits its journal event and state change together.
//! Failed assertions are recorded independently. Network clients must also pass network_route.
//!
//! Endpoints and responses: `docs/admin-api.md` (OpenAPI).

#[path = "catalog.rs"]
mod catalog;
#[path = "customers.rs"]
mod customers;
#[path = "direct.rs"]
mod direct;
#[path = "templates.rs"]
mod templates;
use std::collections::HashMap;
use std::io::Read;
use std::net::IpAddr;

use aws_lc_rs::rand::{SecureRandom, SystemRandom};
use jiff::Timestamp;
use jiff::civil::Date;
use postgres::{Client, Transaction};
use ppc_db::journal::{self, Antrag};
use ppc_db::protokoll::{self, AdminAktion, Bestaetigung};
use ppc_journal::kanon;
use ppc_signer::protokoll as hmac_v1;
use ppc_uhr::Uhr;
use serde::Deserialize;
use serde::de::DeserializeOwned;
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use tiny_http::{Header, Method, Request, Response, Server};
use uuid::Uuid;

use crate::b64;
use crate::netz::{self, Netz};
use crate::stufe::{self, Stufe};
use crate::webauthn::{self, Partei};

/// Log ID for machine access (such as SD-01, own identifier).
pub const PROTOKOLL_ADMIN: &str = "PPC-ADMIN-v1";
/// Head with the individual confirmation of stage 3.
pub const KOPF_BESTAETIGUNG: &str = "PPC-Bestaetigung";
/// Biggest request in bytes.
pub const KOERPER_MAX: usize = 64 * 1024;

/// A machine client (admin-MCP, reports). Only level 1 (Ch. 13 Admin-MCP: changing tools never
/// without passkey).
#[derive(Clone)]
pub struct Maschine {
    pub id: String,
    pub geheimnis: Vec<u8>,
}

impl std::fmt::Debug for Maschine {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Maschine")
            .field("id", &self.id)
            .finish_non_exhaustive()
    }
}

/// Content of the file with the machine clients (`PPC_ADMIN_CLIENTS`).
#[derive(Debug, Deserialize)]
pub struct MaschinenDatei {
    pub clients: Vec<MaschinenEintrag>,
}

#[derive(Deserialize)]
pub struct MaschinenEintrag {
    pub id: String,
    pub geheimnis_hex: String,
}

impl std::fmt::Debug for MaschinenEintrag {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("MaschinenEintrag")
            .field("id", &self.id)
            .finish_non_exhaustive()
    }
}

impl MaschinenDatei {
    pub fn maschinen(self) -> Result<Vec<Maschine>, String> {
        self.clients
            .into_iter()
            .map(|c| {
                let g = hex::decode(&c.geheimnis_hex)
                    .map_err(|_| format!("{}: Geheimnis nicht hex", c.id))?;
                if g.len() < hmac_v1::GEHEIMNIS_MIN {
                    return Err(format!("{}: Geheimnis zu kurz", c.id));
                }
                Ok(Maschine {
                    id: c.id,
                    geheimnis: g,
                })
            })
            .collect()
    }
}

/// Service settings.
#[derive(Debug, Clone)]
pub struct Einstellung {
    pub partei: Partei,
    /// Office network (O-30). Empty = nothing allowed.
    pub netze: Vec<Netz>,
    pub maschinen: Vec<Maschine>,
}

/// A request, regardless of the HTTP server.
#[derive(Debug)]
pub struct Anfrage<'a> {
    pub methode: &'a str,
    /// Path with query, e.g. `/v1/vorgang/…/anzeige?k=…`.
    pub pfad: &'a str,
    pub koepfe: &'a [(String, String)],
    pub koerper: &'a [u8],
    pub adresse: IpAddr,
}

impl Anfrage<'_> {
    fn kopf(&self, name: &str) -> Option<&str> {
        self.koepfe
            .iter()
            .find(|(k, _)| k.eq_ignore_ascii_case(name))
            .map(|(_, v)| v.as_str())
    }
}

/// Answer: Status and JSON bodies.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Antwort {
    pub status: u16,
    pub koerper: String,
}

impl Antwort {
    pub fn json(&self) -> Value {
        serde_json::from_str(&self.koerper).unwrap_or(Value::Null)
    }
}

/// Endpoint error.
#[derive(Debug)]
struct F {
    status: u16,
    text: String,
    /// Entry in the log (account, reason).
    protokoll: Option<(Option<String>, String)>,
    /// The following changes are retained despite rejection (e.g. The meeting was closed.
    behalten: bool,
}

fn f(status: u16, text: impl Into<String>) -> F {
    F {
        status,
        text: text.into(),
        protokoll: None,
        behalten: false,
    }
}

/// Rejected registration: the client only experiences "rejected", the reason is in the protocol.
fn abgelehnt(konto: Option<&str>, grund: impl Into<String>) -> F {
    F {
        status: 401,
        text: "Anmeldung abgelehnt".into(),
        protokoll: Some((konto.map(str::to_string), grund.into())),
        // The challenge or enrolment code stays used: each attempt costs a new challenge.
        behalten: true,
    }
}

fn db(e: postgres::Error) -> F {
    // Injured test rules are input errors, everything else is internal.
    match e.as_db_error() {
        Some(d) if d.code().code().starts_with("23") => f(409, d.message().to_string()),
        Some(d) => f(500, d.message().to_string()),
        None => f(500, e.to_string()),
    }
}

type Erg = Result<(u16, Value), F>;

/// Tested Assertion: account, credential, binding the challenge, challenge ID.
type Geprueft = (String, Vec<u8>, Option<Vec<u8>>, Uuid);

/// Who asks?
#[derive(Debug, Clone)]
enum Wer {
    Sitzung {
        id: Uuid,
        konto: String,
        hoechste: Stufe,
        freigabe_bis: Option<Timestamp>,
    },
    Maschine(String),
}

impl Wer {
    fn name(&self) -> String {
        match self {
            Wer::Sitzung { konto, .. } => konto.clone(),
            Wer::Maschine(m) => format!("maschine:{m}"),
        }
    }
}

/// The service.
pub struct Dienst {
    e: Einstellung,
    uhr: Box<dyn Uhr>,
    nonces: HashMap<(String, String), i64>,
    zufall: SystemRandom,
}

impl std::fmt::Debug for Dienst {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Dienst")
            .field("e", &self.e)
            .finish_non_exhaustive()
    }
}

fn sha(d: &[u8]) -> Vec<u8> {
    Sha256::digest(d).to_vec()
}

fn geschaeftsdatum(t: Timestamp) -> Date {
    t.in_tz("Europe/Vienna")
        .map(|z| z.date())
        .unwrap_or_else(|_| t.to_zoned_datetime(jiff::tz::TimeZone::UTC).date())
}

fn koerper<T: DeserializeOwned>(k: &[u8]) -> Result<T, F> {
    serde_json::from_slice(k).map_err(|e| f(400, format!("Körper: {e}")))
}

fn b64_feld(s: &str, name: &str) -> Result<Vec<u8>, F> {
    b64::decode(s).ok_or_else(|| f(400, format!("{name}: kein base64url")))
}

fn uuid_feld(s: &str) -> Result<Uuid, F> {
    Uuid::parse_str(s).map_err(|_| f(404, "unbekannt"))
}

fn konto_id_gueltig(k: &str) -> bool {
    let b = k.as_bytes();
    (2..=40).contains(&b.len())
        && b[0].is_ascii_lowercase()
        && b.iter()
            .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || b"._-".contains(c))
}

/// Binding a single confirmation (level 3) to exactly one request.
pub fn bindung(pfad: &str, koerper: &[u8]) -> Result<Vec<u8>, String> {
    let k: Value = if koerper.is_empty() {
        Value::Null
    } else {
        serde_json::from_slice(koerper).map_err(|e| e.to_string())?
    };
    let b = kanon::kanonisch(&json!({"pfad": pfad, "koerper": k})).map_err(|e| e.to_string())?;
    Ok(sha(&b))
}

/// Common fields of each writing action.
#[derive(Debug, Deserialize)]
struct Aktion {
    grund: String,
    #[serde(default)]
    it_ticket_id: Option<String>,
}

/// A WebAuthn assertion from the client (all base64url).
#[derive(Debug, Deserialize)]
struct Assertion {
    challenge_id: String,
    credential_id: String,
    client_data_json: String,
    authenticator_data: String,
    signatur: String,
}

impl Dienst {
    pub fn neu(e: Einstellung, uhr: Box<dyn Uhr>) -> Self {
        Self {
            e,
            uhr,
            nonces: HashMap::new(),
            zufall: SystemRandom::new(),
        }
    }

    fn zufall(&self, n: usize) -> Vec<u8> {
        let mut v = vec![0u8; n];
        // AWS-LC reads from the operating system; if that fails, the server is useless.
        if self.zufall.fill(&mut v).is_err() {
            panic!("Zufallsquelle des Betriebssystems nicht verfügbar");
        }
        v
    }

    /// Worked out a request.
    pub fn bearbeiten(&mut self, c: &mut Client, a: &Anfrage<'_>) -> Antwort {
        let jetzt = self.uhr.jetzt();
        if !netz::erlaubt(&self.e.netze, a.adresse) {
            return antwort(403, &json!({"fehler": "nur aus dem Büronetz (O-30)"}));
        }
        if a.koerper.len() > KOERPER_MAX {
            return antwort(413, &json!({"fehler": "Anfrage zu groß"}));
        }
        let erg = match c.transaction() {
            Err(e) => Err(db(e)),
            Ok(mut tx) => match self.route(&mut tx, a, jetzt) {
                Ok(r) => tx.commit().map(|()| r).map_err(db),
                Err(e) if e.behalten => tx.commit().map_err(db).and(Err(e)),
                Err(e) => Err(e), // Roll back on error
            },
        };
        match erg {
            Ok((s, v)) => antwort(s, &v),
            Err(e) => {
                if let Some((konto, grund)) = &e.protokoll
                    && c.execute(
                        "INSERT INTO admin.anmeldung (zeit, konto_id, adresse, ergebnis, grund)
                         VALUES ($1, $2, $3, 'abgelehnt', left($4, 200))",
                        &[&jetzt, konto, &a.adresse, grund],
                    )
                    .is_err()
                {
                    return antwort(503, &json!({"error":"Audit unavailable"}));
                }
                if e.status >= 500 {
                    eprintln!(
                        "ppc-admin: {} {}: {}",
                        a.methode,
                        a.pfad.split('?').next().unwrap_or_default(),
                        e.text
                    );
                    return antwort(e.status, &json!({"fehler": "interner Fehler"}));
                }
                antwort(e.status, &json!({"fehler": e.text}))
            }
        }
    }

    fn route(&mut self, tx: &mut Transaction<'_>, a: &Anfrage<'_>, jetzt: Timestamp) -> Erg {
        let (pfad, abfrage) = a.pfad.split_once('?').unwrap_or((a.pfad, ""));
        let s: Vec<&str> = pfad.trim_start_matches('/').split('/').collect();
        match (a.methode, s.as_slice()) {
            ("GET", ["v1", "gesund"]) => {
                return Ok((
                    200,
                    json!({"dienst": "ppc-admin", "version": env!("CARGO_PKG_VERSION")}),
                ));
            }
            ("POST", ["v1", "anmeldung", "start"]) => return self.anmeldung_start(tx, a, jetzt),
            ("POST", ["v1", "anmeldung", "abschluss"]) => {
                return self.anmeldung_abschluss(tx, a, jetzt);
            }
            ("POST", ["v1", "passkey", "registrierung", "start"]) => {
                return self.registrierung_start(tx, a, jetzt);
            }
            ("POST", ["v1", "passkey", "registrierung", "abschluss"]) => {
                return self.registrierung_abschluss(tx, a, jetzt);
            }
            ("GET", ["v1", "vorgang", id, "anzeige"]) => {
                let k = abfrage
                    .split('&')
                    .find_map(|p| p.strip_prefix("k="))
                    .unwrap_or_default();
                return self.vorgang_anzeige(tx, &uuid_feld(id)?, k, jetzt);
            }
            ("POST", ["v1", "vorgang", id, "bestaetigen"]) => {
                return self.vorgang_bestaetigen(tx, &uuid_feld(id)?, a, jetzt);
            }
            _ => {}
        }
        let wer = self.wer(tx, a, jetzt)?;
        match (a.methode, s.as_slice()) {
            ("GET", ["v1", "ich"]) => Ok((200, self.ich(tx, &wer)?)),
            ("POST", ["v1", "abmeldung"]) => {
                let Wer::Sitzung { id, .. } = &wer else {
                    return Err(f(400, "keine Sitzung"));
                };
                tx.execute(
                    "UPDATE admin.sitzung SET beendet_am = $2, beendet_grund = 'abmeldung'
                      WHERE id = $1 AND beendet_am IS NULL",
                    &[id, &jetzt],
                )
                .map_err(db)?;
                Ok((200, json!({"abgemeldet": true})))
            }
            ("GET", ["v1", "artikel"]) => {
                self.stufe(tx, &wer, Stufe::Lesen, a, jetzt)?;
                let rows=tx.query("SELECT a.artikelnummer,a.name,a.status,p.brutto_cent::text,
                 (SELECT sum(menge) FROM lager.bestand WHERE artikelnummer=a.artikelnummer),
                 (SELECT count(*) FROM katalog.medium WHERE artikelnummer=a.artikelnummer AND art='bild')
                 FROM katalog.artikel a LEFT JOIN preis.aktuell p USING(artikelnummer)
                 ORDER BY a.angelegt DESC,a.artikelnummer LIMIT 101",&[]).map_err(db)?;
                let artikel:Vec<_>=rows.iter().take(100).map(|r|json!({
                 "nummer":r.get::<_,String>(0),"name":r.get::<_,String>(1),"status":r.get::<_,String>(2),
                 "brutto_cent":r.get::<_,Option<String>>(3),"bestand":r.get::<_,Option<i64>>(4),"bilder":r.get::<_,i64>(5)
                })).collect();
                Ok((200, json!({"artikel":artikel,"weitere":rows.len()>100})))
            }
            ("POST", ["v1", "artikel", "entwurf"]) => {
                let b = self.stufe(tx, &wer, Stufe::Aendern, a, jetzt)?;
                #[derive(Deserialize)]
                #[serde(deny_unknown_fields)]
                struct Eingabe {
                    nummer: String,
                    hersteller: String,
                    gruppe: String,
                    grund: String,
                    csv: String,
                    speichern: bool,
                }
                let k: Eingabe = koerper(a.koerper)?;
                let mut reader = csv::ReaderBuilder::new()
                    .delimiter(b';')
                    .from_reader(k.csv.as_bytes());
                let kopf = include_str!("../../../docs/vorlagen/artikel-v1.csv")
                    .trim_start_matches('\u{feff}')
                    .lines()
                    .next()
                    .unwrap_or_default();
                if !reader
                    .headers()
                    .map_err(|_| f(400, "CSV-Kopf"))?
                    .iter()
                    .eq(kopf.split(';'))
                {
                    return Err(f(400, "CSV-Kopf"));
                }
                let mut rows = reader.records();
                let row = rows
                    .next()
                    .and_then(Result::ok)
                    .ok_or_else(|| f(400, "Datenzeile fehlt"))?;
                if rows.next().is_some()
                    || row.iter().any(|v| {
                        v.trim_start().starts_with(['=', '+', '-', '@'])
                            || v.chars().any(char::is_control)
                    })
                    || row[0].trim().is_empty()
                    || row[0].len() > 80
                    || &row[5] != "Stk"
                    || k.nummer == "A-000000"
                {
                    return Err(f(400, "Genau eine gültige Artikelzeile in Stück erwartet"));
                }
                let ok=tx.query_opt("SELECT g.ust_bp FROM katalog.artikelgruppe g,katalog.hersteller h WHERE g.id=$1 AND h.id=$2 AND h.name=$3",
                &[&k.gruppe,&k.hersteller,&&row[2]]).map_err(db)?;
                let ust: i32 = ok
                    .ok_or_else(|| f(400, "Hersteller oder Gruppe unbekannt"))?
                    .get(0);
                if row[6].parse::<i32>().ok().and_then(|v| v.checked_mul(100)) != Some(ust) {
                    return Err(f(400, "Steuersatz passt nicht zur Gruppe"));
                }
                let artikel = ppc_katalog::artikel::Artikel {
                    artikelnummer: k.nummer,
                    hersteller_id: k.hersteller,
                    gruppe_id: k.gruppe,
                    name: row[1].into(),
                    mpn: (!row[3].is_empty()).then(|| row[3].into()),
                    gtin: (!row[4].is_empty()).then(|| row[4].into()),
                    beschreibung: String::new(),
                    aufschlag: None,
                    mindestaufschlag: None,
                    produktrabatt: Default::default(),
                    zoll: Default::default(),
                    paketabgabe: Default::default(),
                };
                artikel.pruefen().map_err(|_| f(400, "Artikel ungültig"))?;
                if tx.query_opt("SELECT 1 FROM katalog.artikel WHERE artikelnummer=$1 OR gtin=$2 OR (hersteller_id=$3 AND mpn=$4) LIMIT 1",&[&artikel.artikelnummer,&artikel.gtin,&artikel.hersteller_id,&artikel.mpn]).map_err(db)?.is_some(){return Err(f(409,"Artikel bereits vorhanden"));}
                let info = json!({"quelle":&row[0],"nummer":artikel.artikelnummer,"name":artikel.name,"hersteller":artikel.hersteller_id,"gruppe":artikel.gruppe_id});
                if !k.speichern {
                    return Ok((200, info));
                }
                if k.csv.trim_start_matches('\u{feff}').trim()
                    == include_str!("../../../docs/vorlagen/artikel-v1.csv")
                        .trim_start_matches('\u{feff}')
                        .trim()
                    || &row[0] == "A001"
                {
                    return Err(f(400, "Musterzeile ersetzen"));
                }
                let zeit = ppc_katalog::db::Zeit {
                    jetzt,
                    datum: jetzt
                        .in_tz("Europe/Vienna")
                        .map_err(|_| f(500, "Zeitzone"))?
                        .date(),
                };
                ppc_katalog::db::artikel_anlegen(tx, &artikel, &wer.name(), &zeit)
                    .map_err(|_| f(409, "Entwurf konnte nicht angelegt werden"))?;
                let source = self.buchen(
                    tx,
                    &wer,
                    Stufe::Aendern,
                    "admin.artikel_entwurf",
                    &k.grund,
                    b,
                    None,
                    json!({"artikelnummer":artikel.artikelnummer}),
                    jetzt,
                )?;
                if lab_probes() {
                    ppc_db::outbox::enqueue(tx, source, ppc_db::outbox::PROBE, 1).map_err(db)?;
                }
                Ok((201, info))
            }
            (
                "POST",
                [
                    "v1",
                    "customers",
                    op @ ("save" | "lock" | "release" | "invite"),
                ],
            ) if lab_probes() => self.direct(tx, &wer, a, jetzt, op),
            ("GET", ["v1", "customers"]) if lab_probes() && !legacy_import() => {
                self.direct(tx, &wer, a, jetzt, "list")
            }
            ("GET", ["v1", "customers"]) if lab_probes() => {
                self.customers(tx, &wer, a, jetzt, "list")
            }
            ("POST", ["v1", "customers", op @ ("preview" | "apply")])
                if lab_probes() && legacy_import() =>
            {
                self.customers(tx, &wer, a, jetzt, op)
            }
            ("GET", ["v1", "catalog"]) if lab_probes() => self.catalog_list(tx, &wer, a, jetzt),
            (
                "POST",
                [
                    "v1",
                    "catalog",
                    action @ ("master" | "save" | "history" | "publish" | "lock" | "archive"),
                ],
            ) if lab_probes() => self.catalog_action(tx, &wer, a, jetzt, action),
            ("GET", ["v1", "templates"]) if lab_probes() => self.templates(tx, &wer, a, jetzt),
            ("POST", ["v1", "templates", "authorize"]) if lab_probes() => {
                let request: Value = koerper(a.koerper)?;
                if request["art"] != "aktion"
                    || !(request["pfad"] == "/v1/templates/release"
                        || request["pfad"] == "/v1/customers/release"
                        || request["pfad"] == "/v1/customers/invite"
                        || (legacy_import() && request["pfad"] == "/v1/customers/apply")
                        || request["pfad"] == "/v1/catalog/publish")
                {
                    return Err(f(403, "Only template approval"));
                }
                self.bestaetigung_start(tx, &wer, a, jetzt)
            }
            ("POST", ["v1", "templates", "confirm"]) if lab_probes() => {
                self.bestaetigung_abschluss(tx, &wer, a, jetzt)
            }
            (
                "POST",
                [
                    "v1",
                    "templates",
                    action @ ("release" | "preview" | "printed"),
                ],
            ) if lab_probes() => self.template_action(tx, &wer, a, jetzt, action),
            // Chapter 48 §2: everything that waits for an admin, most urgent first.
            ("GET", ["v1", "offene-punkte"]) => {
                self.stufe(tx, &wer, Stufe::Lesen, a, jetzt)?;
                offene_punkte(tx)
            }
            ("GET", ["v1", "jobs"]) => {
                self.stufe(tx, &wer, Stufe::Lesen, a, jetzt)?;
                let filter = abfrage.strip_prefix("state=").unwrap_or("all");
                if !matches!(
                    filter,
                    "all" | "queued" | "running" | "failed" | "uncertain" | "expired" | "done"
                ) {
                    return Err(f(400, "Invalid state"));
                }
                let rows=tx.query("SELECT id,purpose,revision,state,attempts,generation,error_code,
                created_at,next_at,lease_until,expires_at,completed_at,event_id, (SELECT row_to_json(m)::text FROM outbox.mail_probe m WHERE m.job_id=outbox.job.id), EXISTS(SELECT FROM outbox.preview p WHERE p.job_id=outbox.job.id AND p.expires_at>now()) FROM outbox.job
                WHERE ($1='all' OR state=$1)
                ORDER BY (state IN ('failed','uncertain','expired')) DESC, (state='done'),created_at DESC,id LIMIT 101",&[&filter]).map_err(db)?;
                let jobs:Vec<Value>=rows.iter().take(100).map(|r|json!({
                 "id":r.get::<_,Uuid>(0),"purpose":r.get::<_,String>(1),"revision":r.get::<_,i32>(2),
                 "state":r.get::<_,String>(3),"attempts":r.get::<_,i32>(4),"generation":r.get::<_,i32>(5),
                 "error":r.get::<_,Option<String>>(6),"created":r.get::<_,Timestamp>(7).to_string(),
                 "next":r.get::<_,Timestamp>(8).to_string(),"lease":r.get::<_,Option<Timestamp>>(9).map(|v|v.to_string()),
                 "expires":r.get::<_,Timestamp>(10).to_string(),"completed":r.get::<_,Option<Timestamp>>(11).map(|v|v.to_string()),
                 "event":r.get::<_,Uuid>(12),"preview":lab_probes() && r.get::<_,bool>(14),"receipt":r.get::<_,Option<String>>(13).and_then(|v|serde_json::from_str::<Value>(&v).ok())
                })).collect();
                Ok((
                    200,
                    json!({"jobs":jobs,"more":rows.len()>100,"probes":lab_probes()}),
                ))
            }
            ("POST", ["v1", "jobs", "sample-pdf"]) if lab_probes() => {
                self.stufe(tx, &wer, Stufe::Aendern, a, jetzt)?;
                #[derive(Deserialize)]
                #[serde(deny_unknown_fields)]
                struct Sample {
                    id: Uuid,
                }
                let sample: Sample = koerper(a.koerper)?;
                if let Some(row)=tx.query_opt("SELECT pdf,attachment_sha256 FROM outbox.paper_sample WHERE id=$1 AND pdf IS NOT NULL AND created_at>now()-interval '24 hours'",&[&sample.id]).map_err(db)?{
 let pdf:Vec<u8>=row.get(0);
 let hash:String=row.get(1);
 if hex::encode(Sha256::digest(&pdf))!=hash{return Err(f(409,"Paper mismatch"))}
 return Ok((200,json!({"pdf":b64::encode(&pdf),"sha256":hash})))
 }
                let row=tx.query_opt("SELECT p.pdf,m.attachment_sha256 FROM outbox.preview p JOIN outbox.mail_probe m USING(job_id)
 JOIN outbox.job j ON j.id=p.job_id WHERE p.job_id=$1 AND j.state='done' AND j.purpose LIKE 'lab.mail.capture.%'
 AND m.state='sent' AND p.expires_at>clock_timestamp()",&[&sample.id]).map_err(db)?.ok_or_else(||f(404,"Sample unavailable"))?;
                let pdf: Vec<u8> = row.get(0);
                let hash: String = row.get(1);
                if hex::encode(Sha256::digest(&pdf)) != hash {
                    return Err(f(409, "Sample mismatch"));
                }
                Ok((200, json!({"pdf":b64::encode(&pdf),"sha256":hash})))
            }
            ("POST", ["v1", "jobs", "mail-probe"]) if lab_probes() => {
                let b = self.stufe(tx, &wer, Stufe::Aendern, a, jetzt)?;
                #[derive(Deserialize)]
                #[serde(deny_unknown_fields)]
                struct Probe {
                    #[serde(default)]
                    capture: bool,
                    #[serde(default)]
                    customer: bool,
                    route_revision: Option<i32>,
                    kind: String,
                }
                let probe: Probe = koerper(a.koerper)?;
                if !matches!(
                    probe.kind.as_str(),
                    "confirmation" | "invoice" | "correction" | "withdrawal"
                ) {
                    return Err(f(400, "Invalid template"));
                }

                let (prefix, reason) = if probe.capture {
                    ("lab.mail.capture", "ShopLab isolated Mailpit")
                } else {
                    ("lab.mail", "ShopLab M-Con discard")
                };
                let purpose = format!("{prefix}.{}", probe.kind);
                let event = self.buchen(
                    tx,
                    &wer,
                    Stufe::Aendern,
                    "admin.job_probe",
                    if probe.customer {
                        "ShopLab customer preference"
                    } else {
                        reason
                    },
                    b,
                    None,
                    json!({"purpose":purpose,"customer_sample":probe.customer}),
                    jetzt,
                )?;
                let (revision, layout) = if probe.capture {
                    templates::latest(tx, &probe.kind)?
                } else {
                    (1, Value::Null)
                };
                let id = if probe.customer {
                    if !probe.capture {
                        return Err(f(400, "Customer sample requires PDF"));
                    }
                    tx.query_one(
                        "SELECT pg_advisory_xact_lock(701925,hashtext($1))",
                        &[&templates::CUSTOMER],
                    )
                    .map_err(db)?;
                    let (route_revision, route) = templates::latest(tx, templates::CUSTOMER)?;
                    if Some(route_revision) != probe.route_revision {
                        return Err(f(409, "Refresh delivery preference"));
                    }
                    if route == "paper" {
                        let layout: Option<ppc_docgen::lab::Layout> =
                            serde_json::from_value(layout)
                                .map_err(|_| f(500, "Invalid revision"))?;
                        let pdf = ppc_docgen::lab::sample(&probe.kind, event, layout.as_ref())
                            .ok_or_else(|| f(422, "Render failed"))?;
                        tx.execute("INSERT INTO outbox.paper_sample(id,kind,revision,attachment_sha256,pdf) VALUES($1,$2,$3,$4,$5)",&[&event,&probe.kind,&revision,&hex::encode(pdf.sha256),&pdf.inhalt]).map_err(db)?;
                        return Ok((201, json!({"id":event,"paper":true})));
                    }
                    ppc_db::outbox::enqueue(tx, event, &purpose, revision).map_err(db)?
                } else {
                    ppc_db::outbox::enqueue(tx, event, &purpose, revision).map_err(db)?
                };

                Ok((201, json!({"id":id})))
            }
            ("POST", ["v1", "jobs", "probe"]) if lab_probes() => {
                let b = self.stufe(tx, &wer, Stufe::Aendern, a, jetzt)?;
                let event = self.buchen(
                    tx,
                    &wer,
                    Stufe::Aendern,
                    "admin.job_probe",
                    "ShopLab retry test",
                    b,
                    None,
                    json!({"purpose":ppc_db::outbox::RETRY_PROBE}),
                    jetzt,
                )?;
                let id = ppc_db::outbox::enqueue(tx, event, ppc_db::outbox::RETRY_PROBE, 1)
                    .map_err(db)?;
                Ok((201, json!({"id":id})))
            }
            ("POST", ["v1", "jobs", "retry"]) => {
                let b = self.stufe(tx, &wer, Stufe::Aendern, a, jetzt)?;
                #[derive(Deserialize)]
                #[serde(deny_unknown_fields)]
                struct Retry {
                    id: Uuid,
                    generation: i32,
                    reason: String,
                }
                let request: Retry = koerper(a.koerper)?;
                if request.reason.trim().is_empty() || request.reason.chars().count() > 500 {
                    return Err(f(400, "Reason required"));
                }
                if !ppc_db::outbox::release(tx, request.id, request.generation).map_err(db)? {
                    return Err(f(409, "Refresh job status"));
                }
                let event = self.buchen(
                    tx,
                    &wer,
                    Stufe::Aendern,
                    "admin.job_retry",
                    &request.reason,
                    b,
                    None,
                    json!({"job_id":request.id,"generation":request.generation+1}),
                    jetzt,
                )?;
                Ok((200, json!({"event":event})))
            }
            ("GET", ["v1", "konten"]) => self.konten(tx),
            ("GET", ["v1", "vorgaenge"]) => self.vorgaenge(tx),
            ("POST", ["v1", "bestaetigung", "start"]) => {
                self.bestaetigung_start(tx, &wer, a, jetzt)
            }
            ("POST", ["v1", "bestaetigung", "abschluss"]) => {
                self.bestaetigung_abschluss(tx, &wer, a, jetzt)
            }
            ("POST", ["v1", "konten", id, "name"]) => {
                let b = self.stufe(tx, &wer, Stufe::Aendern, a, jetzt)?;
                self.konto_name(tx, &wer, b, id, a, jetzt)
            }
            ("POST", ["v1", "konten", id, "sperren"]) => {
                let b = self.stufe(tx, &wer, Stufe::Kritisch, a, jetzt)?;
                self.konto_sperren(tx, &wer, b, id, a, jetzt)
            }
            ("POST", ["v1", "passkeys", cid, "widerrufen"]) => {
                let b = self.stufe(tx, &wer, Stufe::Kritisch, a, jetzt)?;
                self.passkey_widerrufen(tx, &wer, b, cid, a, jetzt)
            }
            ("POST", ["v1", "vorgaenge"]) => {
                self.stufe(tx, &wer, Stufe::Hoechste, a, jetzt)?;
                self.vorgang_anlegen(tx, &wer, a, jetzt)
            }
            ("POST", ["v1", "vorgaenge", id, "ausfuehren"]) => {
                self.stufe(tx, &wer, Stufe::Hoechste, a, jetzt)?;
                self.vorgang_ausfuehren(tx, &wer, &uuid_feld(id)?, jetzt)
            }
            ("POST", ["v1", "vorgaenge", id, "abbrechen"]) => {
                let b = self.stufe(tx, &wer, Stufe::Aendern, a, jetzt)?;
                self.vorgang_abbrechen(tx, &wer, b, &uuid_feld(id)?, a, jetzt)
            }
            _ => Err(f(404, "unbekannt")),
        }
    }

    // ------------------------------------------------------------ Anmeldung

    /// Session (bearer token) or machine (protocol v1).
    fn wer(
        &mut self,
        tx: &mut Transaction<'_>,
        a: &Anfrage<'_>,
        jetzt: Timestamp,
    ) -> Result<Wer, F> {
        if let Some(client) = a.kopf(hmac_v1::KOPF_CLIENT) {
            return self.maschine(client, a, jetzt);
        }
        let Some(token) = a
            .kopf("Authorization")
            .and_then(|h| h.strip_prefix("Bearer "))
            .and_then(b64::decode)
        else {
            return Err(f(401, "Anmeldung fehlt"));
        };
        let r = tx
            .query_opt(
                "SELECT s.id, s.konto_id, k.hoechste_stufe, s.freigabe_bis, s.zuletzt_aktiv,
                        s.ablauf_absolut, s.beendet_am IS NOT NULL, k.gesperrt,
                        p.widerrufen_am IS NOT NULL,s.remembered
                   FROM admin.sitzung s JOIN admin.konto k ON k.id = s.konto_id
                   JOIN admin.passkey p ON p.credential_id = s.credential_id
                  WHERE s.token_sha256 = $1 FOR UPDATE OF s",
                &[&sha(&token)],
            )
            .map_err(db)?
            .ok_or_else(|| f(401, "Sitzung unbekannt"))?;
        let id: Uuid = r.get(0);
        let zuletzt: Timestamp = r.get(4);
        let ablauf: Timestamp = r.get(5);
        if r.get::<_, bool>(6) {
            return Err(f(401, "Sitzung beendet"));
        }
        let ende = if r.get::<_, bool>(7) {
            Some("sperre")
        } else if r.get::<_, bool>(8) {
            Some("widerruf")
        } else if jetzt >= ablauf {
            Some("ablauf")
        } else if jetzt.duration_since(zuletzt)
            >= if r.get::<_, bool>(9) {
                stufe::TRUSTED_IDLE
            } else {
                stufe::LEERLAUF
            }
        {
            Some("leerlauf")
        } else {
            None
        };
        if let Some(g) = ende {
            // The end should remain, even if the request is rejected.
            tx.execute(
                "UPDATE admin.sitzung SET beendet_am = $2, beendet_grund = $3 WHERE id = $1",
                &[&id, &jetzt, &g],
            )
            .map_err(db)?;
            return Err(F {
                status: 401,
                text: format!("Sitzung beendet ({g})"),
                protokoll: None,
                behalten: true,
            });
        }
        tx.execute(
            "UPDATE admin.sitzung SET zuletzt_aktiv = $2 WHERE id = $1",
            &[&id, &jetzt],
        )
        .map_err(db)?;
        let hoechste = Stufe::aus_zahl(r.get(2)).ok_or_else(|| f(500, "Stufe ungültig"))?;
        Ok(Wer::Sitzung {
            id,
            konto: r.get(1),
            hoechste,
            freigabe_bis: r.get(3),
        })
    }

    fn maschine(&mut self, client: &str, a: &Anfrage<'_>, jetzt: Timestamp) -> Result<Wer, F> {
        let (Some(zeit), Some(nonce), Some(sig)) = (
            a.kopf(hmac_v1::KOPF_ZEIT),
            a.kopf(hmac_v1::KOPF_NONCE),
            a.kopf(hmac_v1::KOPF_SIGNATUR),
        ) else {
            return Err(f(401, "Anmeldung fehlt"));
        };
        let Some(m) = self.e.maschinen.iter().find(|m| m.id == client) else {
            return Err(f(401, "Anmeldung ungültig"));
        };
        let zeit: i64 = zeit.parse().map_err(|_| f(401, "Zeit ungültig"))?;
        let s = jetzt.as_second();
        if (zeit - s).abs() > hmac_v1::ZEITFENSTER {
            return Err(f(401, "Zeit außerhalb des Fensters"));
        }
        if !hmac_v1::nonce_gueltig(nonce) {
            return Err(f(401, "Nonce ungültig"));
        }
        let zeile = hmac_v1::signierzeile_fuer(
            PROTOKOLL_ADMIN,
            a.methode,
            a.pfad,
            client,
            zeit,
            nonce,
            a.koerper,
        );
        if !hmac_v1::hmac_pruefen(&m.geheimnis, &zeile, sig) {
            return Err(f(401, "Anmeldung ungültig"));
        }
        self.nonces
            .retain(|_, t| (s - *t).abs() <= hmac_v1::ZEITFENSTER);
        if self
            .nonces
            .insert((client.to_string(), nonce.to_string()), s)
            .is_some()
        {
            return Err(f(401, "Nonce schon verwendet"));
        }
        Ok(Wer::Maschine(client.to_string()))
    }

    /// Check the step of an action (Chapter 41 §4) and provide the type of confirmation.
    fn stufe(
        &self,
        tx: &mut Transaction<'_>,
        wer: &Wer,
        noetig: Stufe,
        a: &Anfrage<'_>,
        jetzt: Timestamp,
    ) -> Result<Bestaetigung, F> {
        let Wer::Sitzung {
            id,
            hoechste,
            freigabe_bis,
            ..
        } = wer
        else {
            return if noetig == Stufe::Lesen {
                Ok(Bestaetigung::Keine)
            } else {
                Err(f(403, "Maschinenzugang nur Stufe 1 (lesen)"))
            };
        };
        if noetig > *hoechste {
            return Err(f(
                403,
                format!("Konto darf höchstens Stufe {}", hoechste.zahl()),
            ));
        }
        let frei = freigabe_bis.is_some_and(|t| t > jetzt);
        match noetig {
            Stufe::Lesen | Stufe::Aendern => Ok(Bestaetigung::Keine),
            Stufe::Kritisch => {
                if let Some(bid) = a.kopf(KOPF_BESTAETIGUNG) {
                    let bid = Uuid::parse_str(bid).map_err(|_| f(403, "Bestätigung ungültig"))?;
                    let b = bindung(a.pfad, a.koerper).map_err(|e| f(400, e))?;
                    let n = tx
                        .execute(
                            "UPDATE admin.challenge SET eingeloest_am = $4
                              WHERE id = $1 AND zweck = 'aktion' AND sitzung_id = $2 AND bindung = $3
                                AND bestaetigt_am IS NOT NULL AND eingeloest_am IS NULL
                                AND bestaetigt_am > $5",
                            &[&bid, id, &b, &jetzt, &(jetzt - stufe::EINZELBESTAETIGUNG)],
                        )
                        .map_err(db)?;
                    if n != 1 {
                        return Err(f(
                            403,
                            "Bestätigung ungültig, abgelaufen oder für eine andere Anfrage",
                        ));
                    }
                    Ok(Bestaetigung::Passkey)
                } else if frei {
                    Ok(Bestaetigung::Freigabesitzung)
                } else {
                    Err(f(
                        403,
                        "Stufe 3: Passkey-Bestätigung oder Freigabesitzung nötig",
                    ))
                }
            }
            Stufe::Hoechste => {
                if frei {
                    Ok(Bestaetigung::Transaktionsbestaetigung)
                } else {
                    Err(f(403, "Stufe 4: zuerst Freigabesitzung öffnen"))
                }
            }
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn challenge_anlegen(
        &self,
        tx: &mut Transaction<'_>,
        zweck: &str,
        konto: Option<&str>,
        sitzung: Option<Uuid>,
        bindung: Option<&[u8]>,
        einrichtung: Option<&[u8]>,
        challenge: &[u8],
        jetzt: Timestamp,
    ) -> Result<Uuid, F> {
        let id = Uuid::new_v4();
        tx.execute(
            "INSERT INTO admin.challenge (id, zweck, challenge, konto_id, sitzung_id, bindung,
                                          einrichtung, angelegt, ablauf)
             VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9)",
            &[
                &id,
                &zweck,
                &challenge,
                &konto,
                &sitzung,
                &bindung,
                &einrichtung,
                &jetzt,
                &(jetzt + stufe::CHALLENGE),
            ],
        )
        .map_err(db)?;
        Ok(id)
    }

    /// Options for `navigator.credentials.get` or `WebAuthNAuthenticatorGetAssertion`.
    fn get_optionen(&self, challenge: &[u8], erlaubt: &[Vec<u8>]) -> Value {
        json!({
            "challenge": b64::encode(challenge),
            "rpId": self.e.partei.rp_id,
            "timeout": 120_000,
            "userVerification": "required",
            "allowCredentials": erlaubt.iter().map(|c| json!({"type": "public-key", "id": b64::encode(c)})).collect::<Vec<_>>(),
        })
    }

    fn passkeys_von(
        tx: &mut Transaction<'_>,
        konto: &str,
        nur_hardware: bool,
    ) -> Result<Vec<Vec<u8>>, F> {
        Ok(tx
            .query(
                "SELECT p.credential_id FROM admin.passkey p JOIN admin.konto k ON k.id = p.konto_id
                  WHERE p.konto_id = $1 AND p.widerrufen_am IS NULL AND NOT k.gesperrt
                    AND (p.hardware OR NOT $2) ORDER BY p.angelegt",
                &[&konto, &nur_hardware],
            )
            .map_err(db)?
            .iter()
            .map(|r| r.get(0))
            .collect())
    }

    fn anmeldung_start(&self, tx: &mut Transaction<'_>, a: &Anfrage<'_>, jetzt: Timestamp) -> Erg {
        #[derive(Deserialize)]
        struct K {
            konto: String,
        }
        let k: K = koerper(a.koerper)?;
        if !konto_id_gueltig(&k.konto) {
            return Err(f(400, "Konto ungültig"));
        }
        if tx
            .query_opt(
                "SELECT 1 FROM admin.konto WHERE id=$1 AND locked_until>$2",
                &[&k.konto, &jetzt],
            )
            .map_err(db)?
            .is_some()
        {
            return Err(f(429, "Account temporarily locked"));
        }
        // Unknown or blocked accounts get the same answer without keys (no information about which
        // accounts exist).
        let bekannt = tx
            .query_opt("SELECT 1 FROM admin.konto WHERE id = $1", &[&k.konto])
            .map_err(db)?
            .is_some();
        let erlaubt = if bekannt {
            Self::passkeys_von(tx, &k.konto, false)?
        } else {
            Vec::new()
        };
        let ch = self.zufall(32);
        let id = self.challenge_anlegen(
            tx,
            "anmeldung",
            bekannt.then_some(k.konto.as_str()),
            None,
            None,
            None,
            &ch,
            jetzt,
        )?;
        Ok((
            200,
            json!({"challenge_id": id, "publicKey": self.get_optionen(&ch, &erlaubt)}),
        ))
    }

    /// Check an assertion against an open challenge; consume it. Delivered (account, credential,
    /// counter new).
    fn assertion(
        &self,
        tx: &mut Transaction<'_>,
        x: &Assertion,
        zweck: &str,
        sitzung: Option<Uuid>,
        jetzt: Timestamp,
    ) -> Result<Geprueft, F> {
        let cid = b64_feld(&x.credential_id, "credential_id")?;
        let chid = Uuid::parse_str(&x.challenge_id)
            .map_err(|_| abgelehnt(None, "challenge_id ungültig"))?;
        let r = tx
            .query_opt(
                "UPDATE admin.challenge SET verbraucht_am = $3
                  WHERE id = $1 AND zweck = $2 AND verbraucht_am IS NULL AND ablauf > $3
                    AND sitzung_id IS NOT DISTINCT FROM $4
                  RETURNING challenge, konto_id, bindung",
                &[&chid, &zweck, &jetzt, &sitzung],
            )
            .map_err(db)?
            .ok_or_else(|| abgelehnt(None, "Challenge unbekannt, verbraucht oder abgelaufen"))?;
        let challenge: Vec<u8> = r.get(0);
        let ch_konto: Option<String> = r.get(1);
        let bindung: Option<Vec<u8>> = r.get(2);
        let p = tx
            .query_opt(
                "SELECT p.konto_id, p.oeffentlich, p.zaehler, p.widerrufen_am IS NULL, NOT k.gesperrt AND (k.locked_until IS NULL OR k.locked_until <= $2)
                   FROM admin.passkey p JOIN admin.konto k ON k.id = p.konto_id
                  WHERE p.credential_id = $1 FOR UPDATE OF p,k",
                &[&cid,&jetzt],
            )
            .map_err(db)?
            .ok_or_else(|| abgelehnt(ch_konto.as_deref(), "Passkey unbekannt"))?;
        let konto: String = p.get(0);
        if ch_konto.as_deref().is_some_and(|k| k != konto) {
            return Err(abgelehnt(
                ch_konto.as_deref(),
                "Passkey gehört zu einem anderen Konto",
            ));
        }
        if !p.get::<_, bool>(3) {
            return Err(abgelehnt(Some(&konto), "Passkey widerrufen"));
        }
        if !p.get::<_, bool>(4) {
            return Err(abgelehnt(Some(&konto), "Konto gesperrt"));
        }
        let cose: Vec<u8> = p.get(1);
        let zaehler: i64 = p.get(2);
        let ok = webauthn::assertion_pruefen(
            &b64_feld(&x.client_data_json, "client_data_json")?,
            &b64_feld(&x.authenticator_data, "authenticator_data")?,
            &b64_feld(&x.signatur, "signatur")?,
            &challenge,
            &cose,
            zaehler,
            &self.e.partei,
        )
        .map_err(|e| abgelehnt(Some(&konto), e.0))?;
        tx.execute(
            "UPDATE admin.passkey SET zaehler = $2, zuletzt_benutzt = $3 WHERE credential_id = $1",
            &[&cid, &i64::from(ok.zaehler), &jetzt],
        )
        .map_err(db)?;
        Ok((konto, cid, bindung, chid))
    }

    fn anmeldung_abschluss(
        &self,
        tx: &mut Transaction<'_>,
        a: &Anfrage<'_>,
        jetzt: Timestamp,
    ) -> Erg {
        let x: Assertion = koerper(a.koerper)?;
        let (konto, cid, _, _) = self.assertion(tx, &x, "anmeldung", None, jetzt)?;
        let token = self.zufall(32);
        let id = Uuid::new_v4();
        let remember = lab_probes()
            && a.kopf("X-PPC-Admin") == Some("1")
            && a.kopf("X-PPC-Remember") == Some("1");
        tx.execute(
            "INSERT INTO admin.sitzung (id, token_sha256, konto_id, credential_id, adresse,
                                        angelegt, zuletzt_aktiv, ablauf_absolut,remembered)
             VALUES ($1, $2, $3, $4, $5, $6, $6, $7,$8)",
            &[
                &id,
                &sha(&token),
                &konto,
                &cid,
                &a.adresse,
                &jetzt,
                &(jetzt + stufe::SITZUNG_MAX),
                &remember,
            ],
        )
        .map_err(db)?;
        tx.execute(
            "INSERT INTO admin.anmeldung (zeit, konto_id, adresse, ergebnis, grund)
             VALUES ($1, $2, $3, 'erfolg', 'Passkey')",
            &[&jetzt, &konto, &a.adresse],
        )
        .map_err(db)?;
        Ok((
            200,
            json!({
                "token": b64::encode(&token),
                "sitzung_id": id,
                "konto": konto,
                "remembered":remember,"leerlauf_s": (if remember{stufe::TRUSTED_IDLE}else{stufe::LEERLAUF}).as_secs(),
                "ablauf_absolut": (jetzt + stufe::SITZUNG_MAX).to_string(),
            }),
        ))
    }

    // ---------------------------------------------------------- Registrierung

    fn registrierung_start(
        &self,
        tx: &mut Transaction<'_>,
        a: &Anfrage<'_>,
        jetzt: Timestamp,
    ) -> Erg {
        #[derive(Deserialize)]
        struct K {
            einrichtungscode: String,
        }
        let k: K = koerper(a.koerper)?;
        let code = sha(k.einrichtungscode.as_bytes());
        let r = tx
            .query_opt(
                "SELECT e.konto_id, e.hardware_noetig, k.name, k.benutzer_handle
                   FROM admin.einrichtung e JOIN admin.konto k ON k.id = e.konto_id
                  WHERE e.code_sha256 = $1 AND e.verbraucht_am IS NULL AND e.ablauf > $2
                    AND NOT k.gesperrt",
                &[&code, &jetzt],
            )
            .map_err(db)?
            .ok_or_else(|| {
                abgelehnt(
                    None,
                    "Einrichtungscode unbekannt, verbraucht oder abgelaufen",
                )
            })?;
        let konto: String = r.get(0);
        let hardware: bool = r.get(1);
        let name: String = r.get(2);
        let handle: Vec<u8> = r.get(3);
        let vorhanden = Self::passkeys_von(tx, &konto, false)?;
        let ch = self.zufall(32);
        let id = self.challenge_anlegen(
            tx,
            "registrierung",
            Some(&konto),
            None,
            None,
            Some(&code),
            &ch,
            jetzt,
        )?;
        let mut auswahl = json!({"residentKey": "preferred", "userVerification": "required"});
        if hardware {
            auswahl["authenticatorAttachment"] = json!("cross-platform");
        }
        Ok((
            200,
            json!({
                "challenge_id": id,
                "hardware_noetig": hardware,
                "publicKey": {
                    "rp": {"id": self.e.partei.rp_id, "name": "PPCShop Admin"},
                    "user": {"id": b64::encode(&handle), "name": konto, "displayName": name},
                    "challenge": b64::encode(&ch),
                    "pubKeyCredParams": [
                        {"type": "public-key", "alg": webauthn::ES256},
                        {"type": "public-key", "alg": webauthn::EDDSA},
                        {"type": "public-key", "alg": webauthn::RS256}
                    ],
                    "timeout": 300_000,
                    "attestation": "direct",
                    "authenticatorSelection": auswahl,
                    "excludeCredentials": vorhanden.iter().map(|c| json!({"type": "public-key", "id": b64::encode(c)})).collect::<Vec<_>>(),
                }
            }),
        ))
    }

    fn registrierung_abschluss(
        &self,
        tx: &mut Transaction<'_>,
        a: &Anfrage<'_>,
        jetzt: Timestamp,
    ) -> Erg {
        #[derive(Deserialize)]
        struct K {
            challenge_id: String,
            client_data_json: String,
            attestation_object: String,
            bezeichnung: String,
        }
        let k: K = koerper(a.koerper)?;
        if k.bezeichnung.trim().is_empty() || k.bezeichnung.chars().count() > 100 {
            return Err(f(400, "Bezeichnung 1 bis 100 Zeichen"));
        }
        let chid = Uuid::parse_str(&k.challenge_id)
            .map_err(|_| abgelehnt(None, "challenge_id ungültig"))?;
        let r = tx
            .query_opt(
                "UPDATE admin.challenge SET verbraucht_am = $2
                  WHERE id = $1 AND zweck = 'registrierung' AND verbraucht_am IS NULL AND ablauf > $2
                  RETURNING challenge, konto_id, einrichtung",
                &[&chid, &jetzt],
            )
            .map_err(db)?
            .ok_or_else(|| abgelehnt(None, "Challenge unbekannt, verbraucht oder abgelaufen"))?;
        let challenge: Vec<u8> = r.get(0);
        let konto: String = r.get(1);
        let code: Vec<u8> = r.get(2);
        let e = tx
            .query_opt(
                "UPDATE admin.einrichtung SET verbraucht_am = $2
                  WHERE code_sha256 = $1 AND verbraucht_am IS NULL AND ablauf > $2
                  RETURNING hardware_noetig",
                &[&code, &jetzt],
            )
            .map_err(db)?
            .ok_or_else(|| abgelehnt(Some(&konto), "Einrichtungscode schon verbraucht"))?;
        let hardware_noetig: bool = e.get(0);
        let reg = webauthn::registrierung_pruefen(
            &b64_feld(&k.client_data_json, "client_data_json")?,
            &b64_feld(&k.attestation_object, "attestation_object")?,
            &challenge,
            &self.e.partei,
        )
        .map_err(|e| abgelehnt(Some(&konto), e.0))?;
        if hardware_noetig && !reg.hardware {
            return Err(abgelehnt(
                Some(&konto),
                "Hardware-Schlüssel verlangt, Passkey ist synchronisierbar",
            ));
        }
        let s = &reg.schluessel;
        let aaguid = Uuid::from_bytes(s.aaguid);
        tx.execute(
            "INSERT INTO admin.passkey (credential_id, konto_id, alg, oeffentlich, zaehler, hardware,
                                        aaguid, attestierung, bezeichnung, angelegt)
             VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, $10)",
            &[
                &s.credential_id,
                &konto,
                &s.alg,
                &s.cose,
                &i64::from(reg.zaehler),
                &reg.hardware,
                &aaguid,
                &reg.attestierung,
                &k.bezeichnung.trim(),
                &jetzt,
            ],
        )
        .map_err(db)?;
        let nutzlast = json!({
            "konto": konto,
            "credential_sha256": hex::encode(sha(&s.credential_id)),
            "alg": s.alg,
            "hardware": reg.hardware,
            "aaguid": aaguid.to_string(),
            "attestierung": reg.attestierung,
        });
        journal::buchen(
            tx,
            &Antrag {
                event_id: Uuid::new_v4(),
                typ: "ADMIN_PASSKEY_REGISTRIERT".into(),
                schema_version: 1,
                business_date: geschaeftsdatum(jetzt),
                actor: konto.clone(),
                payload_kanon: kanon::kanonisch(&nutzlast).map_err(|e| f(500, e.to_string()))?,
                geschaefts_ref: String::new(),
                vorgang_id: None,
                refs_event_id: None,
                doc_sha256: Vec::new(),
            },
        )
        .map_err(db)?;
        Ok((
            201,
            json!({"credential_id": b64::encode(&s.credential_id), "hardware": reg.hardware, "alg": s.alg}),
        ))
    }

    // --------------------------------------------------------- Bestätigungen

    fn bestaetigung_start(
        &self,
        tx: &mut Transaction<'_>,
        wer: &Wer,
        a: &Anfrage<'_>,
        jetzt: Timestamp,
    ) -> Erg {
        let Wer::Sitzung {
            id,
            konto,
            hoechste,
            ..
        } = wer
        else {
            return Err(f(403, "nur mit Sitzung"));
        };
        #[derive(Deserialize)]
        struct K {
            art: String,
            #[serde(default)]
            pfad: Option<String>,
            #[serde(default)]
            koerper: Option<Value>,
        }
        let k: K = koerper(a.koerper)?;
        if *hoechste < Stufe::Kritisch {
            return Err(f(403, "Konto hat keine Stufe 3"));
        }
        let (zweck, b) = match k.art.as_str() {
            "freigabesitzung" => ("freigabesitzung", None),
            "aktion" => {
                let pfad = k.pfad.ok_or_else(|| f(400, "pfad fehlt"))?;
                let koerper = k.koerper.map(|v| v.to_string()).unwrap_or_default();
                (
                    "aktion",
                    Some(bindung(&pfad, koerper.as_bytes()).map_err(|e| f(400, e))?),
                )
            }
            _ => return Err(f(400, "art: freigabesitzung oder aktion")),
        };
        let erlaubt = Self::passkeys_von(tx, konto, false)?;
        let ch = self.zufall(32);
        let cid = self.challenge_anlegen(
            tx,
            zweck,
            Some(konto),
            Some(*id),
            b.as_deref(),
            None,
            &ch,
            jetzt,
        )?;
        Ok((
            200,
            json!({"challenge_id": cid, "publicKey": self.get_optionen(&ch, &erlaubt)}),
        ))
    }

    fn bestaetigung_abschluss(
        &self,
        tx: &mut Transaction<'_>,
        wer: &Wer,
        a: &Anfrage<'_>,
        jetzt: Timestamp,
    ) -> Erg {
        let Wer::Sitzung { id, .. } = wer else {
            return Err(f(403, "nur mit Sitzung"));
        };
        let x: Assertion = koerper(a.koerper)?;
        let zweck: String = tx
            .query_opt(
                "SELECT zweck FROM admin.challenge WHERE id = $1 AND sitzung_id = $2",
                &[
                    &Uuid::parse_str(&x.challenge_id)
                        .map_err(|_| f(400, "challenge_id ungültig"))?,
                    id,
                ],
            )
            .map_err(db)?
            .map(|r| r.get(0))
            .ok_or_else(|| f(403, "Challenge unbekannt"))?;
        let (_, _, _, chid) = self.assertion(tx, &x, &zweck, Some(*id), jetzt)?;
        if zweck == "freigabesitzung" {
            let bis = jetzt + stufe::FREIGABE;
            tx.execute(
                "UPDATE admin.sitzung SET freigabe_bis = $2 WHERE id = $1",
                &[id, &bis],
            )
            .map_err(db)?;
            Ok((200, json!({"freigabe_bis": bis.to_string()})))
        } else {
            tx.execute(
                "UPDATE admin.challenge SET bestaetigt_am = $2 WHERE id = $1",
                &[&chid, &jetzt],
            )
            .map_err(db)?;
            Ok((
                200,
                json!({"bestaetigung_id": chid, "gueltig_bis": (jetzt + stufe::EINZELBESTAETIGUNG).to_string()}),
            ))
        }
    }

    // ------------------------------------------------------------- Lesen

    fn ich(&self, tx: &mut Transaction<'_>, wer: &Wer) -> Result<Value, F> {
        Ok(match wer {
            Wer::Maschine(m) => json!({"maschine": m, "hoechste_stufe": 1}),
            Wer::Sitzung {
                id,
                konto,
                freigabe_bis,
                ..
            } => {
                let r = tx
                    .query_one(
                        "SELECT name, hoechste_stufe FROM admin.konto WHERE id = $1",
                        &[konto],
                    )
                    .map_err(db)?;
                json!({
                    "konto": konto,
                    "name": r.get::<_, String>(0),
                    "lab":lab_probes(),"hoechste_stufe": r.get::<_, i16>(1),
                    "sitzung_id": id,
                    "freigabe_bis": freigabe_bis.map(|t| t.to_string()),
                })
            }
        })
    }

    fn konten(&self, tx: &mut Transaction<'_>) -> Erg {
        let mut v = Vec::new();
        for r in tx
            .query(
                "SELECT id, name, hoechste_stufe, gesperrt FROM admin.konto ORDER BY id",
                &[],
            )
            .map_err(db)?
        {
            let id: String = r.get(0);
            let keys: Vec<Value> = tx
                .query(
                    "SELECT credential_id, bezeichnung, hardware, alg, angelegt, zuletzt_benutzt,
                            widerrufen_am FROM admin.passkey WHERE konto_id = $1 ORDER BY angelegt",
                    &[&id],
                )
                .map_err(db)?
                .iter()
                .map(|p| {
                    json!({
                        "credential_id": b64::encode(&p.get::<_, Vec<u8>>(0)),
                        "bezeichnung": p.get::<_, String>(1),
                        "hardware": p.get::<_, bool>(2),
                        "alg": p.get::<_, i32>(3),
                        "angelegt": p.get::<_, Timestamp>(4).to_string(),
                        "zuletzt_benutzt": p.get::<_, Option<Timestamp>>(5).map(|t| t.to_string()),
                        "widerrufen_am": p.get::<_, Option<Timestamp>>(6).map(|t| t.to_string()),
                    })
                })
                .collect();
            v.push(json!({
                "id": id,
                "name": r.get::<_, String>(1),
                "hoechste_stufe": r.get::<_, i16>(2),
                "gesperrt": r.get::<_, bool>(3),
                "passkeys": keys,
            }));
        }
        Ok((200, json!({"konten": v})))
    }

    fn vorgaenge(&self, tx: &mut Transaction<'_>) -> Erg {
        let v: Vec<Value> = tx
            .query(
                "SELECT id, konto_id, aktion, inhalt_kanon, status, angelegt, bestaetigen_bis,
                        ausfuehrbar_ab, it_ticket_id
                   FROM admin.vorgang WHERE status IN ('offen', 'bestaetigt') ORDER BY angelegt",
                &[],
            )
            .map_err(db)?
            .iter()
            .map(|r| {
                json!({
                    "id": r.get::<_, Uuid>(0),
                    "konto": r.get::<_, String>(1),
                    "aktion": r.get::<_, String>(2),
                    "inhalt": serde_json::from_slice::<Value>(&r.get::<_, Vec<u8>>(3)).unwrap_or(Value::Null),
                    "status": r.get::<_, String>(4),
                    "angelegt": r.get::<_, Timestamp>(5).to_string(),
                    "bestaetigen_bis": r.get::<_, Timestamp>(6).to_string(),
                    "ausfuehrbar_ab": r.get::<_, Option<Timestamp>>(7).map(|t| t.to_string()),
                    "it_ticket_id": r.get::<_, Option<String>>(8),
                })
            })
            .collect();
        Ok((200, json!({"vorgaenge": v})))
    }

    // ------------------------------------------------- Aktionen Stufe 2 und 3

    #[allow(clippy::too_many_arguments)]
    fn buchen(
        &self,
        tx: &mut Transaction<'_>,
        wer: &Wer,
        stufe: Stufe,
        aktion: &str,
        grund: &str,
        bestaetigung: Bestaetigung,
        ticket: Option<String>,
        details: Value,
        jetzt: Timestamp,
    ) -> Result<Uuid, F> {
        if grund.trim().is_empty() || grund.chars().count() > 2000 {
            return Err(f(400, "Grund 1 bis 2000 Zeichen"));
        }
        let g = protokoll::admin_aktion_buchen(
            tx,
            &AdminAktion {
                admin: wer.name(),
                stufe: stufe.zahl(),
                aktion: aktion.into(),
                grund: grund.trim().into(),
                bestaetigung,
                it_ticket_id: ticket,
                business_date: geschaeftsdatum(jetzt),
                geschaefts_ref: String::new(),
                details,
            },
        )
        .map_err(|e| f(409, e))?;
        tx.query_one(
            "SELECT event_id FROM journal.ereignis WHERE seq = $1",
            &[&g.seq],
        )
        .map(|r| r.get(0))
        .map_err(db)
    }

    fn konto_name(
        &self,
        tx: &mut Transaction<'_>,
        wer: &Wer,
        b: Bestaetigung,
        id: &str,
        a: &Anfrage<'_>,
        jetzt: Timestamp,
    ) -> Erg {
        #[derive(Deserialize)]
        struct K {
            name: String,
            #[serde(flatten)]
            a: Aktion,
        }
        let k: K = koerper(a.koerper)?;
        let n = tx
            .execute(
                "UPDATE admin.konto SET name = $2, geaendert = $3 WHERE id = $1",
                &[&id, &k.name, &jetzt],
            )
            .map_err(db)?;
        if n == 0 {
            return Err(f(404, "Konto unbekannt"));
        }
        let ev = self.buchen(
            tx,
            wer,
            Stufe::Aendern,
            "admin.konto_name",
            &k.a.grund,
            b,
            k.a.it_ticket_id,
            json!({"konto": id}),
            jetzt,
        )?;
        Ok((200, json!({"event_id": ev})))
    }

    fn konto_sperren(
        &self,
        tx: &mut Transaction<'_>,
        wer: &Wer,
        b: Bestaetigung,
        id: &str,
        a: &Anfrage<'_>,
        jetzt: Timestamp,
    ) -> Erg {
        let k: Aktion = koerper(a.koerper)?;
        let n = tx
            .execute(
                "UPDATE admin.konto SET gesperrt = true, geaendert = $2 WHERE id = $1 AND NOT gesperrt",
                &[&id, &jetzt],
            )
            .map_err(db)?;
        if n == 0 {
            return Err(f(409, "Konto unbekannt oder schon gesperrt"));
        }
        let beendet = tx
            .execute(
                "UPDATE admin.sitzung SET beendet_am = $2, beendet_grund = 'sperre'
                  WHERE konto_id = $1 AND beendet_am IS NULL",
                &[&id, &jetzt],
            )
            .map_err(db)?;
        tx.execute(
            "UPDATE admin.vorgang SET status = 'abgebrochen', erledigt_am = $2, erledigt_von = $3
              WHERE konto_id = $1 AND status IN ('offen', 'bestaetigt')",
            &[&id, &jetzt, &wer.name()],
        )
        .map_err(db)?;
        let ev = self.buchen(
            tx,
            wer,
            Stufe::Kritisch,
            "admin.konto_sperren",
            &k.grund,
            b,
            k.it_ticket_id,
            json!({"konto": id, "sitzungen_beendet": beendet}),
            jetzt,
        )?;
        Ok((200, json!({"event_id": ev, "sitzungen_beendet": beendet})))
    }

    fn passkey_widerrufen(
        &self,
        tx: &mut Transaction<'_>,
        wer: &Wer,
        b: Bestaetigung,
        cid: &str,
        a: &Anfrage<'_>,
        jetzt: Timestamp,
    ) -> Erg {
        let k: Aktion = koerper(a.koerper)?;
        let c = b64::decode(cid).ok_or_else(|| f(404, "Passkey unbekannt"))?;
        let r = tx
            .query_opt(
                "UPDATE admin.passkey SET widerrufen_am = $2
                  WHERE credential_id = $1 AND widerrufen_am IS NULL RETURNING konto_id",
                &[&c, &jetzt],
            )
            .map_err(db)?
            .ok_or_else(|| f(409, "Passkey unbekannt oder schon widerrufen"))?;
        let konto: String = r.get(0);
        tx.execute(
            "UPDATE admin.sitzung SET beendet_am = $2, beendet_grund = 'widerruf'
              WHERE credential_id = $1 AND beendet_am IS NULL",
            &[&c, &jetzt],
        )
        .map_err(db)?;
        let ev = self.buchen(
            tx,
            wer,
            Stufe::Kritisch,
            "admin.passkey_widerrufen",
            &k.grund,
            b,
            k.it_ticket_id,
            json!({"konto": konto, "credential_sha256": hex::encode(sha(&c))}),
            jetzt,
        )?;
        Ok((200, json!({"event_id": ev})))
    }

    // ---------------------------------------------------------- Stufe 4

    fn vorgang_anlegen(
        &self,
        tx: &mut Transaction<'_>,
        wer: &Wer,
        a: &Anfrage<'_>,
        jetzt: Timestamp,
    ) -> Erg {
        #[derive(Deserialize)]
        struct K {
            aktion: String,
            inhalt: Value,
            #[serde(flatten)]
            a: Aktion,
        }
        let k: K = koerper(a.koerper)?;
        if !stufe::VORGANG_AKTIONEN.contains(&k.aktion.as_str()) {
            return Err(f(
                400,
                format!("Aktion {} ist kein Vorgang der Stufe 4", k.aktion),
            ));
        }
        inhalt_pruefen(tx, &k.aktion, &k.inhalt)?;
        if k.a.grund.trim().is_empty() || k.a.grund.chars().count() > 2000 {
            return Err(f(400, "Grund 1 bis 2000 Zeichen"));
        }
        // The server determines what is confirmed: action, content, reason, ticket.
        let fest = json!({
            "aktion": k.aktion,
            "inhalt": k.inhalt,
            "grund": k.a.grund.trim(),
            "it_ticket_id": k.a.it_ticket_id,
            "von": wer.name(),
        });
        let kanon = kanon::kanonisch(&fest).map_err(|e| f(400, e.to_string()))?;
        let id = Uuid::new_v4();
        let anzeige = self.zufall(24);
        tx.execute(
            "INSERT INTO admin.vorgang (id, konto_id, aktion, inhalt_kanon, inhalt_sha256, grund,
                                        it_ticket_id, anzeige_sha256, angelegt, bestaetigen_bis)
             VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, $10)",
            &[
                &id,
                &wer.name(),
                &k.aktion,
                &kanon,
                &sha(&kanon),
                &k.a.grund.trim(),
                &k.a.it_ticket_id,
                &sha(&anzeige),
                &jetzt,
                &(jetzt + stufe::BESTAETIGEN_BIS),
            ],
        )
        .map_err(db)?;
        Ok((
            201,
            json!({
                "id": id,
                "inhalt_sha256": hex::encode(sha(&kanon)),
                "anzeige": format!("/v1/vorgang/{id}/anzeige?k={}", b64::encode(&anzeige)),
                "bestaetigen_bis": (jetzt + stufe::BESTAETIGEN_BIS).to_string(),
            }),
        ))
    }

    /// Loads an open process via the display link (second device).
    fn vorgang_offen(
        tx: &mut Transaction<'_>,
        id: &Uuid,
        k: &str,
        jetzt: Timestamp,
    ) -> Result<(Vec<u8>, Vec<u8>), F> {
        let k = b64::decode(k).ok_or_else(|| f(404, "unbekannt"))?;
        let r = tx
            .query_opt(
                "SELECT inhalt_kanon, inhalt_sha256, status, bestaetigen_bis FROM admin.vorgang
                  WHERE id = $1 AND anzeige_sha256 = $2 FOR UPDATE",
                &[id, &sha(&k)],
            )
            .map_err(db)?
            .ok_or_else(|| f(404, "unbekannt"))?;
        let status: String = r.get(2);
        let bis: Timestamp = r.get(3);
        if status != "offen" {
            return Err(f(409, format!("Vorgang ist {status}")));
        }
        if jetzt >= bis {
            tx.execute(
                "UPDATE admin.vorgang SET status = 'abgelaufen', erledigt_am = $2 WHERE id = $1",
                &[id, &jetzt],
            )
            .map_err(db)?;
            return Ok((Vec::new(), Vec::new()));
        }
        Ok((r.get(0), r.get(1)))
    }

    /// Level 4 key: hardware passkeys of all accounts with level 4.
    fn hardware_schluessel(tx: &mut Transaction<'_>) -> Result<Vec<Vec<u8>>, F> {
        Ok(tx
            .query(
                "SELECT p.credential_id FROM admin.passkey p JOIN admin.konto k ON k.id = p.konto_id
                  WHERE p.hardware AND p.widerrufen_am IS NULL AND NOT k.gesperrt AND k.hoechste_stufe = 4",
                &[],
            )
            .map_err(db)?
            .iter()
            .map(|r| r.get(0))
            .collect())
    }

    fn vorgang_anzeige(
        &self,
        tx: &mut Transaction<'_>,
        id: &Uuid,
        k: &str,
        jetzt: Timestamp,
    ) -> Erg {
        let (kanon, inhalt_sha) = Self::vorgang_offen(tx, id, k, jetzt)?;
        if kanon.is_empty() {
            return Ok((410, json!({"fehler": "Vorgang abgelaufen"})));
        }
        // Challenge derived from the process (Ch. 41 §4): SHA-256 on identification, process,
        // content and chance, so that it applies only to this content.
        let mut m = b"PPC-ADMIN-VORGANG-v1\n".to_vec();
        m.extend(id.as_bytes());
        m.extend(&inhalt_sha);
        m.extend(self.zufall(16));
        let ch = sha(&m);
        let chid = self.challenge_anlegen(
            tx,
            "vorgang",
            None,
            None,
            Some(&inhalt_sha),
            None,
            &ch,
            jetzt,
        )?;
        let erlaubt = Self::hardware_schluessel(tx)?;
        Ok((
            200,
            json!({
                "vorgang": serde_json::from_slice::<Value>(&kanon).unwrap_or(Value::Null),
                "inhalt_sha256": hex::encode(&inhalt_sha),
                "challenge_id": chid,
                "publicKey": self.get_optionen(&ch, &erlaubt),
                "hinweis": "Nur bestätigen, wenn Aktion und Inhalt genau so gewollt sind. Ausführung frühestens 24 h nach der Bestätigung.",
            }),
        ))
    }

    fn vorgang_bestaetigen(
        &self,
        tx: &mut Transaction<'_>,
        id: &Uuid,
        a: &Anfrage<'_>,
        jetzt: Timestamp,
    ) -> Erg {
        #[derive(Deserialize)]
        struct K {
            k: String,
            #[serde(flatten)]
            x: Assertion,
        }
        let k: K = koerper(a.koerper)?;
        let (kanon, inhalt_sha) = Self::vorgang_offen(tx, id, &k.k, jetzt)?;
        if kanon.is_empty() {
            return Ok((410, json!({"fehler": "Vorgang abgelaufen"})));
        }
        let (konto, cid, bindung, _) = self.assertion(tx, &k.x, "vorgang", None, jetzt)?;
        if bindung.as_deref() != Some(inhalt_sha.as_slice()) {
            return Err(abgelehnt(
                Some(&konto),
                "Challenge gehört zu einem anderen Vorgang",
            ));
        }
        let ok = tx
            .query_one(
                "SELECT p.hardware AND k.hoechste_stufe = 4 FROM admin.passkey p
                   JOIN admin.konto k ON k.id = p.konto_id WHERE p.credential_id = $1",
                &[&cid],
            )
            .map_err(db)?
            .get::<_, bool>(0);
        if !ok {
            return Err(abgelehnt(
                Some(&konto),
                "Stufe 4 nur mit Hardware-Schlüssel eines Kontos der Stufe 4",
            ));
        }
        let ab = jetzt + stufe::WARTEZEIT;
        tx.execute(
            "UPDATE admin.vorgang SET status = 'bestaetigt', bestaetigt_am = $2, bestaetigt_mit = $3,
                    ausfuehrbar_ab = $4, ausfuehrbar_bis = $5 WHERE id = $1",
            &[id, &jetzt, &cid, &ab, &(ab + stufe::AUSFUEHRBAR)],
        )
        .map_err(db)?;
        tx.execute(
            "INSERT INTO admin.mitteilung (id, vorgang_id, art, angelegt) VALUES ($1, $2, 'vorgang_bestaetigt', $3)",
            &[&Uuid::new_v4(), id, &jetzt],
        )
        .map_err(db)?;
        Ok((
            200,
            json!({"status": "bestaetigt", "ausfuehrbar_ab": ab.to_string(), "bestaetigt_von": konto}),
        ))
    }

    fn vorgang_ausfuehren(
        &self,
        tx: &mut Transaction<'_>,
        wer: &Wer,
        id: &Uuid,
        jetzt: Timestamp,
    ) -> Erg {
        let r = tx
            .query_opt(
                "SELECT aktion, inhalt_kanon, grund, it_ticket_id, status, ausfuehrbar_ab, ausfuehrbar_bis,
                        bestaetigt_mit
                   FROM admin.vorgang WHERE id = $1 FOR UPDATE",
                &[id],
            )
            .map_err(db)?
            .ok_or_else(|| f(404, "Vorgang unbekannt"))?;
        let status: String = r.get(4);
        if status != "bestaetigt" {
            return Err(f(409, format!("Vorgang ist {status}, nicht bestätigt")));
        }
        let ab: Timestamp = r.get(5);
        let bis: Timestamp = r.get(6);
        if jetzt < ab {
            return Err(f(409, format!("Wartezeit läuft bis {ab}")));
        }
        if jetzt >= bis {
            tx.execute(
                "UPDATE admin.vorgang SET status = 'abgelaufen', erledigt_am = $2 WHERE id = $1",
                &[id, &jetzt],
            )
            .map_err(db)?;
            return Ok((410, json!({"fehler": "Vorgang abgelaufen"})));
        }
        let aktion: String = r.get(0);
        let fest: Value =
            serde_json::from_slice(&r.get::<_, Vec<u8>>(1)).map_err(|e| f(500, e.to_string()))?;
        let inhalt = &fest["inhalt"];
        inhalt_pruefen(tx, &aktion, inhalt)?;
        let ergebnis = self.vorgang_wirkung(tx, &aktion, inhalt, jetzt)?;
        let grund: String = r.get(2);
        let cid: Vec<u8> = r.get(7);
        let ev = self.buchen(
            tx,
            wer,
            Stufe::Hoechste,
            &aktion,
            &grund,
            Bestaetigung::Transaktionsbestaetigung,
            r.get(3),
            json!({"vorgang": id, "inhalt": inhalt, "bestaetigt_mit_sha256": hex::encode(sha(&cid))}),
            jetzt,
        )?;
        tx.execute(
            "UPDATE admin.vorgang SET status = 'ausgefuehrt', erledigt_am = $2, erledigt_von = $3, event_id = $4
              WHERE id = $1",
            &[id, &jetzt, &wer.name(), &ev],
        )
        .map_err(db)?;
        tx.execute(
            "INSERT INTO admin.mitteilung (id, vorgang_id, art, angelegt) VALUES ($1, $2, 'vorgang_ausgefuehrt', $3)",
            &[&Uuid::new_v4(), id, &jetzt],
        )
        .map_err(db)?;
        let mut v = ergebnis;
        v["event_id"] = json!(ev);
        Ok((200, v))
    }

    fn vorgang_wirkung(
        &self,
        tx: &mut Transaction<'_>,
        aktion: &str,
        i: &Value,
        jetzt: Timestamp,
    ) -> Result<Value, F> {
        let konto = i["konto"].as_str().unwrap_or_default();
        match aktion {
            "admin.konto_anlegen" => {
                tx.execute(
                    "INSERT INTO admin.konto (id, name, benutzer_handle, hoechste_stufe, angelegt, geaendert)
                     VALUES ($1, $2, $3, $4, $5, $5)",
                    &[&konto, &i["name"].as_str(), &self.zufall(16), &(i["hoechste_stufe"].as_i64().unwrap_or(1) as i16), &jetzt],
                )
                .map_err(db)?;
                self.einrichtung_anlegen(tx, konto, false, jetzt)
            }
            "admin.passkey_hinzufuegen" => {
                let hw = i["hardware"].as_bool().unwrap_or(false);
                self.einrichtung_anlegen(tx, konto, hw, jetzt)
            }
            "admin.konto_entsperren" => {
                tx.execute(
                    "UPDATE admin.konto SET gesperrt = false, geaendert = $2 WHERE id = $1",
                    &[&konto, &jetzt],
                )
                .map_err(db)?;
                Ok(json!({"konto": konto, "gesperrt": false}))
            }
            "admin.stufe_aendern" => {
                let s = i["hoechste_stufe"].as_i64().unwrap_or(1) as i16;
                tx.execute(
                    "UPDATE admin.konto SET hoechste_stufe = $2, geaendert = $3 WHERE id = $1",
                    &[&konto, &s, &jetzt],
                )
                .map_err(db)?;
                Ok(json!({"konto": konto, "hoechste_stufe": s}))
            }
            _ => Err(f(400, "unbekannte Aktion")),
        }
    }

    fn einrichtung_anlegen(
        &self,
        tx: &mut Transaction<'_>,
        konto: &str,
        hardware: bool,
        jetzt: Timestamp,
    ) -> Result<Value, F> {
        let code = b64::encode(&self.zufall(24));
        einrichtung_speichern(tx, konto, &code, hardware, jetzt).map_err(db)?;
        Ok(
            json!({"konto": konto, "einrichtungscode": code, "gueltig_bis": (jetzt + stufe::EINRICHTUNG).to_string()}),
        )
    }

    fn vorgang_abbrechen(
        &self,
        tx: &mut Transaction<'_>,
        wer: &Wer,
        b: Bestaetigung,
        id: &Uuid,
        a: &Anfrage<'_>,
        jetzt: Timestamp,
    ) -> Erg {
        let k: Aktion = koerper(a.koerper)?;
        let n = tx
            .execute(
                "UPDATE admin.vorgang SET status = 'abgebrochen', erledigt_am = $2, erledigt_von = $3
                  WHERE id = $1 AND status IN ('offen', 'bestaetigt')",
                &[id, &jetzt, &wer.name()],
            )
            .map_err(db)?;
        if n == 0 {
            return Err(f(409, "Vorgang unbekannt oder nicht mehr offen"));
        }
        let ev = self.buchen(
            tx,
            wer,
            Stufe::Aendern,
            "admin.vorgang_abbrechen",
            &k.grund,
            b,
            k.it_ticket_id,
            json!({"vorgang": id}),
            jetzt,
        )?;
        Ok((200, json!({"event_id": ev, "status": "abgebrochen"})))
    }

    // ---------------------------------------------------------- HTTP-Server

    /// Opens up requests `adresse`Until the trial ends. One thing: requests run one after the
    /// other, that keeps the tests simple without further locking.
    pub fn laufen(mut self, c: &mut Client, server: &Server) {
        for anfrage in server.incoming_requests() {
            self.eine(c, anfrage);
        }
    }

    fn eine(&mut self, c: &mut Client, mut r: Request) {
        let methode = match r.method() {
            Method::Get => "GET",
            Method::Post => "POST",
            _ => "ANDERS",
        };
        let pfad = r.url().to_string();
        let mut koepfe: Vec<(String, String)> = r
            .headers()
            .iter()
            .map(|h| {
                (
                    h.field.as_str().as_str().to_string(),
                    h.value.as_str().to_string(),
                )
            })
            .collect();
        // Browser sessions use a host-only cookie. Require a non-simple header
        // and reject foreign origins before consulting ambient credentials.
        let browser = koepfe
            .iter()
            .any(|(n, v)| n.eq_ignore_ascii_case("X-PPC-Admin") && v == "1");
        if browser {
            let unsafe_context = koepfe.iter().any(|(n, v)| {
                n.eq_ignore_ascii_case("Authorization")
                    || (n.eq_ignore_ascii_case("Origin") && !self.e.partei.origins.contains(v))
                    || (n.eq_ignore_ascii_case("Sec-Fetch-Site") && v != "same-origin")
            });
            if unsafe_context {
                let _ = r.respond(Response::from_string("{}").with_status_code(403));
                return;
            }
            let tokens: Vec<_> = koepfe
                .iter()
                .filter(|(n, _)| n.eq_ignore_ascii_case("Cookie"))
                .flat_map(|(_, v)| v.split(';'))
                .filter_map(|s| s.trim().strip_prefix("__Host-ppc-admin="))
                .collect();
            if let [value] = tokens.as_slice()
                && value.len() == 43
            {
                let auth = format!("Bearer {value}");
                koepfe.push(("Authorization".to_owned(), auth));
            }
        }
        let adresse = r.remote_addr().map(|a| a.ip());
        let mut k = Vec::new();
        let zu_gross = r
            .as_reader()
            .take(KOERPER_MAX as u64 + 1)
            .read_to_end(&mut k)
            .is_err()
            || k.len() > KOERPER_MAX;
        let mut a = match adresse {
            // HTTP requests cannot invoke the legacy account mutation handlers.
            None => antwort(403, &json!({"fehler": "Absender unbekannt"})),
            Some(_) if !network_route(methode, &pfad) => antwort(
                403,
                &json!({"error":"Interactive administrator console required"}),
            ),
            Some(_) if zu_gross => antwort(413, &json!({"fehler": "Anfrage zu groß"})),
            Some(adresse) => self.bearbeiten(
                c,
                &Anfrage {
                    methode,
                    pfad: &pfad,
                    koepfe: &koepfe,
                    koerper: &k,
                    adresse,
                },
            ),
        };
        let mut cookie = None;
        if browser && pfad == "/v1/anmeldung/abschluss" && a.status == 200 {
            if let Ok(mut data) = serde_json::from_str::<Value>(&a.koerper)
                && let Some(value) = data.as_object_mut().and_then(|map| map.remove("token"))
                && let Some(value) = value.as_str()
            {
                cookie = Some(format!(
                    "__Host-ppc-admin={value}; Secure; HttpOnly; SameSite=Strict; Path=/{}",
                    if data["remembered"] == true {
                        format!("; Max-Age={}", stufe::SITZUNG_MAX.as_secs())
                    } else {
                        String::new()
                    }
                ));
                a.koerper = data.to_string();
            } else {
                a = antwort(500, &json!({}));
            }
        } else if browser && (pfad == "/v1/abmeldung" || (a.status == 401 && pfad == "/v1/ich")) {
            cookie = Some(
                "__Host-ppc-admin=; Max-Age=0; Secure; HttpOnly; SameSite=Strict; Path=/"
                    .to_string(),
            );
        }
        let mut resp = Response::from_string(a.koerper).with_status_code(a.status);
        if let Some(value) = cookie
            && let Ok(h) = Header::from_bytes("Set-Cookie", value)
        {
            resp.add_header(h);
        }
        for (n, w) in [
            ("Content-Type", "application/json; charset=utf-8"),
            ("Cache-Control", "no-store"),
            ("X-Content-Type-Options", "nosniff"),
        ] {
            if let Ok(h) = Header::from_bytes(n, w) {
                resp.add_header(h);
            }
        }
        let _ = r.respond(resp);
    }
}

/// Open points with their ticket. The link comes from the ticket system and only counts as https.
fn offene_punkte(tx: &mut Transaction<'_>) -> Result<(u16, Value), F> {
    let tickets = ppc_aufgabe::ticket::anzeige(tx).map_err(|e| f(500, &e))?;
    let punkte: Vec<Value> = ppc_aufgabe::offene(tx)
        .map_err(|e| f(500, &e))?
        .iter()
        .map(|p| {
            let t = tickets.get(&p.nummer);
            json!({
                "nummer": p.nummer,
                "typ": p.typ.als_text(),
                "bezug": p.bezug,
                "satz": p.satz,
                "prioritaet": p.prioritaet.als_text(),
                "frist": p.frist.map(|x| x.to_string()),
                "admin_stufe": p.admin_stufe,
                "status": p.status,
                "bearbeiter": p.bearbeiter,
                "ticket": t.and_then(|t| t.it_ticket_id.clone()),
                "ticket_link": t.and_then(|t| t.link.clone()).filter(|l| l.starts_with("https://")),
            })
        })
        .collect();
    Ok((200, json!({"punkte": punkte})))
}

/// Every answer that carries a German `fehler` or `hinweis` gets the English text next to it, in
/// `error` and `hint`. The German fields stay as they are.
fn antwort(status: u16, v: &Value) -> Antwort {
    let mut v = v.clone();
    if let Some(o) = v.as_object_mut() {
        for (deutsch, englisch) in [("fehler", "error"), ("hinweis", "hint")] {
            if let Some(t) = o.get(deutsch).and_then(Value::as_str) {
                let t = ppc_sprache::englisch(t);
                o.insert(englisch.into(), t.into());
            }
        }
    }
    Antwort {
        status,
        koerper: v.to_string(),
    }
}

/// Checks the contents of a step 4 process before it is created and before it is executed.
fn inhalt_pruefen(tx: &mut Transaction<'_>, aktion: &str, i: &Value) -> Result<(), F> {
    let Some(konto) = i["konto"].as_str() else {
        return Err(f(400, "inhalt.konto fehlt"));
    };
    if !konto_id_gueltig(konto) {
        return Err(f(400, "inhalt.konto ungültig"));
    }
    let vorhanden = tx
        .query_opt("SELECT gesperrt FROM admin.konto WHERE id = $1", &[&konto])
        .map_err(db)?
        .map(|r| r.get::<_, bool>(0));
    let stufe_ok = |v: &Value| v.as_i64().is_some_and(|s| (1..=4).contains(&s));
    match aktion {
        "admin.konto_anlegen" => {
            if vorhanden.is_some() {
                return Err(f(409, "Konto gibt es schon"));
            }
            let name = i["name"].as_str().unwrap_or_default();
            if name.trim().is_empty() || name.chars().count() > 200 {
                return Err(f(400, "inhalt.name 1 bis 200 Zeichen"));
            }
            if !stufe_ok(&i["hoechste_stufe"]) {
                return Err(f(400, "inhalt.hoechste_stufe 1 bis 4"));
            }
        }
        "admin.passkey_hinzufuegen" => {
            if vorhanden != Some(false) {
                return Err(f(409, "Konto unbekannt oder gesperrt"));
            }
            if !i["hardware"].is_boolean() && !i["hardware"].is_null() {
                return Err(f(400, "inhalt.hardware true oder false"));
            }
        }
        "admin.konto_entsperren" => {
            if vorhanden != Some(true) {
                return Err(f(409, "Konto unbekannt oder nicht gesperrt"));
            }
        }
        "admin.stufe_aendern" => {
            if vorhanden.is_none() {
                return Err(f(409, "Konto unbekannt"));
            }
            if !stufe_ok(&i["hoechste_stufe"]) {
                return Err(f(400, "inhalt.hoechste_stufe 1 bis 4"));
            }
        }
        _ => return Err(f(400, "unbekannte Aktion")),
    }
    Ok(())
}

/// Creates a configuration code (only its SHA-256 will be saved).
pub fn einrichtung_speichern<C: postgres::GenericClient>(
    c: &mut C,
    konto: &str,
    code: &str,
    hardware: bool,
    jetzt: Timestamp,
) -> Result<(), postgres::Error> {
    c.execute(
        "INSERT INTO admin.einrichtung (code_sha256, konto_id, hardware_noetig, angelegt, ablauf)
         VALUES ($1, $2, $3, $4, $5)",
        &[
            &sha(code.as_bytes()),
            &konto,
            &hardware,
            &jetzt,
            &(jetzt + stufe::EINRICHTUNG),
        ],
    )?;
    Ok(())
}

/// Erstzugang über die Server-Konsole (`ppc-admin einrichten`): nur, solange
/// kein Konto einen gültigen Passkey hat. Legt das Konto mit Stufe 4 an (oder
/// nimmt das vorhandene ohne Passkey), bucht ADMIN_AKTION `admin.einrichten`
/// mit Bestätigung `server_konsole` und gibt den Einrichtungscode zurück.
pub fn einrichten(
    c: &mut Client,
    konto: &str,
    name: &str,
    jetzt: Timestamp,
) -> Result<String, String> {
    if !konto_id_gueltig(konto) {
        return Err("Konto: 2 bis 40 Zeichen a-z, 0-9, . _ -, Beginn mit Buchstabe".into());
    }
    let mut tx = c.transaction().map_err(|e| e.to_string())?;
    tx.execute(
        "SELECT pg_advisory_xact_lock(hashtextextended('admin:einrichten', 0))",
        &[],
    )
    .map_err(|e| e.to_string())?;
    let aktiv: i64 = tx
        .query_one(
            "SELECT count(*) FROM admin.passkey p JOIN admin.konto k ON k.id = p.konto_id
              WHERE p.widerrufen_am IS NULL AND NOT k.gesperrt",
            &[],
        )
        .map_err(|e| e.to_string())?
        .get(0);
    if aktiv > 0 {
        return Err(
            "Es gibt schon Admin-Zugänge mit Passkey: neue Zugänge nur als Vorgang der Stufe 4"
                .into(),
        );
    }
    let mut handle = vec![0u8; 16];
    SystemRandom::new()
        .fill(&mut handle)
        .map_err(|_| "Zufall".to_string())?;
    tx.execute(
        "INSERT INTO admin.konto (id, name, benutzer_handle, hoechste_stufe, angelegt, geaendert)
         VALUES ($1, $2, $3, 4, $4, $4)
         ON CONFLICT (id) DO UPDATE SET hoechste_stufe = 4, gesperrt = false, geaendert = $4",
        &[&konto, &name, &handle, &jetzt],
    )
    .map_err(|e| e.to_string())?;
    let mut z = vec![0u8; 24];
    SystemRandom::new()
        .fill(&mut z)
        .map_err(|_| "Zufall".to_string())?;
    let code = b64::encode(&z);
    einrichtung_speichern(&mut tx, konto, &code, false, jetzt).map_err(|e| e.to_string())?;
    protokoll::admin_aktion_buchen(
        &mut tx,
        &AdminAktion {
            admin: "server-konsole".into(),
            stufe: 4,
            aktion: "admin.einrichten".into(),
            grund: "Erstzugang über die Server-Konsole".into(),
            bestaetigung: Bestaetigung::ServerKonsole,
            it_ticket_id: None,
            business_date: geschaeftsdatum(jetzt),
            geschaefts_ref: String::new(),
            details: json!({"konto": konto}),
        },
    )?;
    tx.commit().map_err(|e| e.to_string())?;
    Ok(code)
}

// Co-author: OpenAI Codex. Reject all other routes before authentication or dispatch.
fn network_route(method: &str, path: &str) -> bool {
    matches!(
        (method, path.split('?').next().unwrap_or_default()),
        (
            "GET",
            "/v1/gesund"
                | "/v1/ich"
                | "/v1/artikel"
                | "/v1/konten"
                | "/v1/customers"
                | "/v1/catalog"
                | "/v1/templates"
                | "/v1/jobs"
                | "/v1/offene-punkte"
        ) | (
            "POST",
            "/v1/anmeldung/start"
                | "/v1/anmeldung/abschluss"
                | "/v1/abmeldung"
                | "/v1/passkey/registrierung/start"
                | "/v1/passkey/registrierung/abschluss"
                | "/v1/artikel/entwurf"
                | "/v1/jobs/retry"
                | "/v1/customers/save"
                | "/v1/customers/lock"
                | "/v1/customers/release"
                | "/v1/customers/invite"
                | "/v1/customers/preview"
                | "/v1/customers/apply"
                | "/v1/catalog/master"
                | "/v1/catalog/save"
                | "/v1/catalog/history"
                | "/v1/catalog/lock"
                | "/v1/catalog/archive"
                | "/v1/catalog/publish"
                | "/v1/templates/preview"
                | "/v1/templates/release"
                | "/v1/templates/authorize"
                | "/v1/templates/confirm"
                | "/v1/templates/printed"
                | "/v1/jobs/sample-pdf"
                | "/v1/jobs/mail-probe"
                | "/v1/jobs/probe"
        )
    )
}
#[test]
fn network_policy() {
    assert!(network_route("POST", "/v1/passkey/registrierung/start"));
    for path in [
        "/v1/konten/alex/name",
        "/v1/konten/alex/sperren",
        "/v1/vorgaenge",
        "/v1/vorgaenge/123/ausfuehren",
        "/v1/passkeys/x/widerrufen",
        "//v1/vorgaenge",
    ] {
        assert!(!network_route("POST", path));
    }
}

fn legacy_import() -> bool {
    std::env::var("PPC_LAB_LEGACY_IMPORT").as_deref() == Ok("1")
}
fn lab_probes() -> bool {
    std::env::var("PPC_LAB_QUEUE_PROBES").as_deref() == Ok("1")
}
