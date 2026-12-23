//! Client for the IT ticket system (ShopPlan Ch. 11 "Ticketschnittstelle", Ch. 48 §2.3, RF-30,
//! RF-33; contract `docs/schnittstellen/ticketsystem.md`).
//!
//! * [`Api`]: the signed calls (HMAC-SHA-256, fresh nonce per call).
//! * [`senden`]: one run over the queue. Decisions are made only in the shop; the ticket follows.
//!
//! Rules of the run:
//! * No database transaction stays open during a network call.
//! * `gesendet` is stored before the first `POST`. If the answer is lost, the same `shop_ref` is
//!   repeated and yields the same ticket.
//! * A notification of the ticket system never changes anything directly. It only marks the ticket;
//!   the run reads the current state with `GET` and acts on that.

use std::cell::Cell;
use std::collections::HashMap;
use std::time::Duration;

use jiff::tz::TimeZone;
use jiff::{SignedDuration, Timestamp};
use ppc_db::postgres::Client;
use ppc_signer::protokoll::{GEHEIMNIS_MIN, hmac_hex};
use serde::Deserialize;
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use uuid::Uuid;

use crate::{Meldung, Prioritaet, Typ, db};

/// Path of the partner interface.
pub const BASIS: &str = "/api/v1/partner/shop";
pub const KOPF_ZEIT: &str = "X-PPC-Zeit";
pub const KOPF_NONCE: &str = "X-PPC-Nonce";
pub const KOPF_SIGNATUR: &str = "X-PPC-Signatur";

const ANTWORT_MAX: u64 = 256 * 1024;
/// Calls per run. The ticket system accepts 120 per minute, the run starts every minute.
const AUFRUFE_JE_LAUF: u32 = 90;
/// Tickets per step and run.
const JE_SCHRITT: i64 = 20;
/// Longest wait after errors.
const WARTEN_MAX_S: i64 = 15 * 60;
/// Every known ticket is read again after this time, in case a notification was lost.
const ABGLEICH_H: i64 = 6;
/// Advisory lock: only one run at a time ('PPCT').
const SPERRE: i64 = 0x5050_4354;

/// The five signed lines. `pfad` contains the query exactly as sent.
pub fn signierzeile(methode: &str, pfad: &str, zeit: &str, nonce: &str, koerper: &[u8]) -> String {
    format!(
        "{methode}\n{pfad}\n{zeit}\n{nonce}\n{}",
        hex::encode(Sha256::digest(koerper))
    )
}

/// Error of a call.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Fehler {
    /// No connection: the call did not reach the ticket system.
    NichtErreichbar(String),
    /// Timeout, proxy error or unusable answer: the call may have been processed.
    Unklar(String),
    /// The ticket system refused; nothing was changed.
    Abgelehnt { status: u16, code: String },
}

impl Fehler {
    /// Other tickets would fail the same way: end the run.
    fn stoppt_lauf(&self) -> bool {
        match self {
            Self::NichtErreichbar(_) | Self::Unklar(_) => true,
            Self::Abgelehnt { status, .. } => matches!(status, 401 | 403 | 429 | 503),
        }
    }

    fn ist_geschlossen(&self) -> bool {
        matches!(self, Self::Abgelehnt { status: 409, code } if code == "ticket_closed")
    }
}

impl std::fmt::Display for Fehler {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::NichtErreichbar(t) => write!(f, "Ticketsystem nicht erreichbar: {t}"),
            Self::Unklar(t) => write!(f, "Antwort des Ticketsystems unklar: {t}"),
            Self::Abgelehnt { status, code } => {
                write!(f, "Ticketsystem lehnt ab: HTTP {status} {code}")
            }
        }
    }
}

impl std::error::Error for Fehler {}

/// A ticket as the ticket system returns it (only the fields the shop needs).
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
pub struct Stand {
    pub ticket_id: String,
    pub shop_ref: String,
    pub status: Status,
    #[serde(default)]
    pub link: Option<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Status {
    Offen,
    InArbeit,
    Inaktiv,
    Abgelaufen,
    /// Closing is scheduled, can still be taken back.
    Erledigt,
    /// Final.
    Geschlossen,
}

impl Status {
    pub fn als_text(self) -> &'static str {
        match self {
            Self::Offen => "offen",
            Self::InArbeit => "in_arbeit",
            Self::Inaktiv => "inaktiv",
            Self::Abgelaufen => "abgelaufen",
            Self::Erledigt => "erledigt",
            Self::Geschlossen => "geschlossen",
        }
    }
}

fn kennung(s: &str, max: usize) -> bool {
    (1..=max).contains(&s.len())
        && s.bytes()
            .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'.' | b'_' | b'-'))
}

/// Access to the ticket system.
pub struct Api {
    url: String,
    geheimnis: Vec<u8>,
    agent: ppc_netz::ureq::Agent,
    aufrufe: Cell<u32>,
}

impl std::fmt::Debug for Api {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Api")
            .field("url", &self.url)
            .finish_non_exhaustive()
    }
}

impl Api {
    /// `url` without path, e.g. `https://tickets.example`. HTTP only on this computer (simulator).
    pub fn neu(
        url: &str,
        geheimnis: Vec<u8>,
        wurzeln_pem: Option<Vec<u8>>,
    ) -> Result<Self, String> {
        let url = url.trim_end_matches('/');
        let wirt = url
            .strip_prefix("https://")
            .or_else(|| {
                url.strip_prefix("http://").filter(|w| {
                    let name = w.rsplit_once(':').map_or(*w, |(n, _)| n);
                    matches!(name, "127.0.0.1" | "localhost" | "[::1]")
                })
            })
            .filter(|w| !w.is_empty() && !w.contains(['/', '@', '?', '#']));
        if wirt.is_none() {
            return Err("PPC_TICKET_URL: nur https:// ohne Pfad".into());
        }
        if geheimnis.len() < GEHEIMNIS_MIN {
            return Err("Geheimnis zu kurz".into());
        }
        Ok(Self {
            url: url.into(),
            geheimnis,
            agent: ppc_netz::client(&ppc_netz::Einstellung {
                wurzeln_pem,
                zeitgrenze: Some(Duration::from_secs(10)),
            })?,
            aufrufe: Cell::new(0),
        })
    }

    fn rufen(&self, methode: &str, weg: &str, koerper: Option<&Value>) -> Result<Value, Fehler> {
        self.aufrufe.set(self.aufrufe.get() + 1);
        let pfad = format!("{BASIS}{weg}");
        let k = koerper.map_or_else(Vec::new, |v| v.to_string().into_bytes());
        let zeit = Timestamp::now().as_second().to_string();
        let nonce = Uuid::new_v4().simple().to_string();
        let sig = hmac_hex(
            &self.geheimnis,
            &signierzeile(methode, &pfad, &zeit, &nonce, &k),
        );
        let mut r = ppc_netz::ureq::http::Request::builder()
            .method(methode)
            .uri(format!("{}{pfad}", self.url))
            .header(KOPF_ZEIT, zeit)
            .header(KOPF_NONCE, nonce)
            .header(KOPF_SIGNATUR, sig)
            .header("Accept", "application/json");
        if !k.is_empty() {
            r = r.header("Content-Type", "application/json");
        }
        let anfrage = r
            .body(k)
            .map_err(|e| Fehler::NichtErreichbar(e.to_string()))?;
        let mut a = self.agent.run(anfrage).map_err(|e| {
            use ppc_netz::ureq::{Error, Timeout};
            let text = e.to_string();
            match e {
                Error::HostNotFound
                | Error::ConnectionFailed
                | Error::Timeout(Timeout::Resolve | Timeout::Connect) => {
                    Fehler::NichtErreichbar(text)
                }
                Error::Io(i) if i.kind() == std::io::ErrorKind::ConnectionRefused => {
                    Fehler::NichtErreichbar(text)
                }
                _ => Fehler::Unklar(text),
            }
        })?;
        let status = a.status().as_u16();
        let b = ppc_netz::koerper(&mut a, ANTWORT_MAX).map_err(Fehler::Unklar)?;
        let wert: Option<Value> = serde_json::from_slice(&b).ok();
        match status {
            200..=299 => wert.ok_or_else(|| Fehler::Unklar(format!("HTTP {status} ohne JSON"))),
            400..=499 | 503 => Err(Fehler::Abgelehnt {
                status,
                code: wert
                    .as_ref()
                    .and_then(|v| v["error"].as_str())
                    .unwrap_or("")
                    .chars()
                    .take(80)
                    .collect(),
            }),
            _ => Err(Fehler::Unklar(format!("HTTP {status}"))),
        }
    }

    /// `GET /health`: reachable, and both sides use the same key.
    pub fn gesund(&self) -> Result<(), Fehler> {
        let v = self.rufen("GET", "/health", None)?;
        if v["status"] == "ok" {
            Ok(())
        } else {
            Err(Fehler::Unklar("health ohne status ok".into()))
        }
    }

    fn stand(v: Value, shop_ref: &str) -> Result<Stand, Fehler> {
        let mut s: Stand = serde_json::from_value(v).map_err(|e| Fehler::Unklar(e.to_string()))?;
        if s.shop_ref != shop_ref || !kennung(&s.ticket_id, 64) {
            return Err(Fehler::Unklar(format!(
                "Antwort gehört nicht zu {shop_ref}"
            )));
        }
        // Shown as a link in the administration: no other scheme.
        s.link = s.link.filter(|l| {
            (l.starts_with("https://") || l.starts_with("http://")) && l.chars().count() <= 500
        });
        Ok(s)
    }

    /// `POST /tickets`. The same `shop_ref` always returns the same ticket.
    pub fn anlegen(&self, shop_ref: &str, inhalt: &Value) -> Result<Stand, Fehler> {
        Self::stand(self.rufen("POST", "/tickets", Some(inhalt))?, shop_ref)
    }

    pub fn lesen(&self, id: &str, shop_ref: &str) -> Result<Stand, Fehler> {
        Self::stand(
            self.rufen("GET", &format!("/tickets/{id}"), None)?,
            shop_ref,
        )
    }

    pub fn kommentieren(&self, id: &str, text: &str) -> Result<(), Fehler> {
        self.rufen(
            "POST",
            &format!("/tickets/{id}/kommentare"),
            Some(&json!({"text": text, "autor": "PPCShop"})),
        )
        .map(|_| ())
    }

    /// `PATCH /tickets/{id}` with `erledigt`, `hinfaellig` or `offen`.
    pub fn setzen(
        &self,
        id: &str,
        shop_ref: &str,
        status: &str,
        kommentar: &str,
    ) -> Result<Stand, Fehler> {
        let k = json!({"status": status, "kommentar": kuerzen(kommentar, 2000)});
        Self::stand(
            self.rufen("PATCH", &format!("/tickets/{id}"), Some(&k))?,
            shop_ref,
        )
    }
}

/// Settings of the run.
#[derive(Debug, Clone)]
pub struct Einstellung {
    /// Customer number for points without a customer (the shop itself).
    pub kunde: String,
    /// Start of the admin page, e.g. `https://admin.example`; `None` = no link in the ticket.
    pub admin_url: Option<String>,
}

impl Einstellung {
    pub fn neu(kunde: &str, admin_url: Option<&str>) -> Result<Self, String> {
        if !kennung(kunde, 40) {
            return Err("PPC_TICKET_KUNDE ungültig".into());
        }
        Ok(Self {
            kunde: kunde.into(),
            admin_url: admin_url.map(|u| u.trim_end_matches('/').to_string()),
        })
    }
}

/// Result of a run.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Bericht {
    pub angelegt: u32,
    pub abgeschlossen: u32,
    pub wieder_geoeffnet: u32,
    pub folgetickets: u32,
    pub kommentare: u32,
    pub rueckfragen: u32,
    /// `shop_ref: error` per failed ticket.
    pub fehler: Vec<String>,
    /// Another run is active, nothing was done.
    pub belegt: bool,
}

impl std::fmt::Display for Bericht {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        if self.belegt {
            return write!(f, "Ein anderer Ticketlauf ist noch aktiv");
        }
        write!(
            f,
            "Tickets: {} angelegt, {} abgeschlossen, {} wieder geöffnet, {} Folgetickets, {} Kommentare, {} Rückfragen",
            self.angelegt,
            self.abgeschlossen,
            self.wieder_geoeffnet,
            self.folgetickets,
            self.kommentare,
            self.rueckfragen
        )
    }
}

fn kuerzen(t: &str, max: usize) -> String {
    if t.chars().count() <= max {
        return t.into();
    }
    let mut s: String = t.chars().take(max - 1).collect();
    s.push('…');
    s
}

fn wien(t: Timestamp) -> jiff::ZonedDateTime {
    t.in_tz("Europe/Vienna")
        .unwrap_or_else(|_| t.to_zoned_datetime(TimeZone::UTC))
}

fn zeitpunkt(t: Timestamp) -> String {
    wien(t).strftime("%d.%m.%Y %H:%M").to_string()
}

/// Everything the run needs to know about a point and its current ticket.
#[derive(Debug)]
struct Zeile {
    shop_ref: String,
    punkt: String,
    generation: i32,
    id: Option<String>,
    typ: Typ,
    bezug: String,
    satz: String,
    frist: Option<Timestamp>,
    prioritaet: Prioritaet,
    punkt_status: String,
    daten: Value,
    entscheidung: String,
    grund: String,
    bearbeiter: Option<String>,
    abgeschlossen: Option<Timestamp>,
    vorgaenger: Option<String>,
    gemeldet_frist: Option<Timestamp>,
    gemeldet_prioritaet: Option<String>,
}

fn zeilen(c: &mut Client, bedingung: &str, jetzt: Timestamp) -> Result<Vec<Zeile>, String> {
    // Only the latest generation counts; reports about a predecessor have no effect (RF-30).
    Ok(c.query(
        &format!(
            "SELECT t.shop_ref, p.nummer, t.generation, t.it_ticket_id, p.typ, p.bezug, p.satz,
                    p.frist, p.prioritaet, p.status, p.daten, p.entscheidung, p.grund, p.bearbeiter,
                    p.abgeschlossen,
                    (SELECT v.it_ticket_id FROM aufgabe.ticket v
                      WHERE v.punkt = p.nummer AND v.generation = t.generation - 1),
                    t.gemeldet_frist, t.gemeldet_prioritaet
               FROM aufgabe.punkt p JOIN aufgabe.ticket t ON t.punkt = p.nummer
              WHERE t.generation = (SELECT max(g.generation) FROM aufgabe.ticket g
                                     WHERE g.punkt = p.nummer)
                AND (t.naechster IS NULL OR t.naechster <= $1) AND ({bedingung})
              ORDER BY CASE p.prioritaet WHEN 'kritisch' THEN 0 WHEN 'dringend' THEN 1 ELSE 2 END,
                       t.naechster NULLS FIRST, t.angelegt, t.shop_ref
              LIMIT {JE_SCHRITT}"
        ),
        &[&jetzt],
    )
    .map_err(db)?
    .iter()
    .map(|r| Zeile {
        shop_ref: r.get(0),
        punkt: r.get(1),
        generation: r.get(2),
        id: r.get(3),
        typ: Typ::aus_text(r.get(4)).unwrap_or(Typ::Betrieb),
        bezug: r.get(5),
        satz: r.get(6),
        frist: r.get(7),
        prioritaet: Prioritaet::aus_text(r.get(8)),
        punkt_status: r.get(9),
        daten: r.get(10),
        entscheidung: r.get(11),
        grund: r.get(12),
        bearbeiter: r.get(13),
        abgeschlossen: r.get(14),
        vorgaenger: r.get(15),
        gemeldet_frist: r.get(16),
        gemeldet_prioritaet: r.get(17),
    })
    .collect())
}

/// Body for `POST /tickets`.
fn inhalt(z: &Zeile, e: &Einstellung) -> Value {
    let b = z.typ.beschreibung();
    let mut text = String::new();
    if let Some(v) = &z.vorgaenger {
        text.push_str(&format!(
            "Folgeticket zu IT-Ticket {v}: Dort geschlossen, im Shop fehlt die Entscheidung.\n\n"
        ));
    }
    text.push_str(&z.satz);
    text.push_str(&format!(
        "\n\nMögliche Entscheidungen: {}\nFrist: {}\nFristregel: {}\nAdmin-Stufe: {}\n\nBitte im Shop entscheiden, nicht hier. Danach schließt der Shop dieses Ticket selbst.",
        b.entscheidungen.join(", ").replace('_', " "),
        z.frist.map_or_else(|| "keine".into(), zeitpunkt),
        b.frist,
        b.admin_stufe,
    ));
    let (art, id) = z.bezug.split_once(':').unwrap_or(("punkt", &z.bezug));
    let mut bezug = json!({"art": art.to_lowercase(), "id": id});
    if let Some(u) = &e.admin_url {
        bezug["url"] = json!(format!("{u}/offene-punkte#{}", z.punkt));
    }
    let kunde = z.daten["kundennummer"]
        .as_str()
        .filter(|k| kennung(k, 40))
        .unwrap_or(&e.kunde);
    let mut v = json!({
        "shop_ref": z.shop_ref,
        "kunde": {"nummer": kunde},
        "kategorie": "admin_entscheidung",
        "prioritaet": match z.prioritaet {
            Prioritaet::Kritisch => "P1",
            Prioritaet::Dringend => "P2",
            Prioritaet::Normal => "P3",
        },
        "betreff": kuerzen(&format!("{}: {}", b.name, z.satz), 200),
        "text": text,
        "bezug": bezug,
    });
    if let Some(f) = z.frist {
        v["fristhinweis"] = json!(wien(f).date().to_string());
    }
    v
}

fn abschluss(z: &Zeile) -> (&'static str, String) {
    let wann = z.abgeschlossen.map(zeitpunkt).unwrap_or_default();
    if z.punkt_status == "hinfaellig" {
        ("hinfaellig", format!("Hinfällig, {wann}: {}", z.grund))
    } else {
        (
            "erledigt",
            format!(
                "Im Shop entschieden: {}, {}, {wann}",
                z.entscheidung.replace('_', " "),
                z.bearbeiter.as_deref().unwrap_or("Admin")
            ),
        )
    }
}

/// Stores the answer of the ticket system. A newly known ID also goes to the point.
pub fn eintragen(
    c: &mut impl ppc_db::postgres::GenericClient,
    shop_ref: &str,
    s: &Stand,
    jetzt: Timestamp,
) -> Result<(), String> {
    let n = c
        .execute(
            "UPDATE aufgabe.ticket SET it_ticket_id = $2, link = coalesce($3, link), status = $4,
                    gesendet = coalesce(gesendet, $5), geprueft = $5, geaendert = $5,
                    versuche = 0, naechster = NULL, fehler = NULL
              WHERE shop_ref = $1",
            &[
                &shop_ref,
                &s.ticket_id,
                &s.link,
                &s.status.als_text(),
                &jetzt,
            ],
        )
        .map_err(db)?;
    if n != 1 {
        return Err(format!("Ticket {shop_ref} unbekannt"));
    }
    // A decision made while the call was running stays `schliessen`.
    c.execute(
        "UPDATE aufgabe.punkt p SET it_ticket_id = $2,
                ticket_status = CASE WHEN ticket_status = 'ausstehend' THEN 'angelegt'
                                     ELSE ticket_status END
           FROM aufgabe.ticket t
          WHERE t.shop_ref = $1 AND p.nummer = t.punkt
            AND t.generation = (SELECT max(g.generation) FROM aufgabe.ticket g WHERE g.punkt = t.punkt)",
        &[&shop_ref, &s.ticket_id],
    )
    .map_err(db)?;
    Ok(())
}

/// Creates the ticket row of the first generation for all points that wait for a ticket.
pub fn vorbereiten(
    c: &mut impl ppc_db::postgres::GenericClient,
    jetzt: Timestamp,
) -> Result<u64, String> {
    c.execute(
        "INSERT INTO aufgabe.ticket (shop_ref, punkt, generation, angelegt, geaendert)
         SELECT nummer, nummer, 1, $1, $1 FROM aufgabe.punkt p
          WHERE ticket_status = 'ausstehend'
            AND NOT EXISTS (SELECT FROM aufgabe.ticket t WHERE t.punkt = p.nummer)
         ON CONFLICT DO NOTHING",
        &[&jetzt],
    )
    .map_err(db)
}

struct Lauf<'a> {
    c: &'a mut Client,
    api: &'a Api,
    e: &'a Einstellung,
    jetzt: Timestamp,
    b: Bericht,
}

/// Ends the run early (outage or budget used up); not an error of the program.
struct Schluss;
type Schritt = Result<Result<(), Schluss>, String>;

/// One run: read marked tickets, create missing ones, close decided ones, report changes.
/// Database errors end the run with `Err`; errors of the ticket system are in the report.
pub fn senden(
    c: &mut Client,
    api: &Api,
    e: &Einstellung,
    jetzt: Timestamp,
) -> Result<Bericht, String> {
    let frei: bool = c
        .query_one("SELECT pg_try_advisory_lock($1)", &[&SPERRE])
        .map_err(db)?
        .get(0);
    if !frei {
        return Ok(Bericht {
            belegt: true,
            ..Bericht::default()
        });
    }
    api.aufrufe.set(0);
    let mut l = Lauf {
        c,
        api,
        e,
        jetzt,
        b: Bericht::default(),
    };
    let r = l.alles();
    let b = l.b;
    let frei = c
        .execute("SELECT pg_advisory_unlock($1)", &[&SPERRE])
        .map_err(db);
    r?;
    frei?;
    Ok(b)
}

impl Lauf<'_> {
    fn alles(&mut self) -> Result<(), String> {
        self.rueckfragen()?;
        vorbereiten(self.c, self.jetzt)?;
        for schritt in [
            Self::pruefen as fn(&mut Self) -> Schritt,
            Self::anlegen,
            Self::schliessen,
            Self::aenderungen,
        ] {
            if schritt(self)?.is_err() {
                break;
            }
        }
        Ok(())
    }

    /// Notes the error and the next attempt: after 1, 2, 4, 8, then every 15 minutes.
    fn fehlschlag(&mut self, z: &Zeile, f: &Fehler) -> Schritt {
        self.c
            .execute(
                "UPDATE aufgabe.ticket SET fehler = $2, versuche = versuche + 1, geaendert = $3,
                        naechster = $3::timestamptz + make_interval(secs =>
                            least(60 * power(2, least(versuche, 10)), $4::bigint)::double precision)
                  WHERE shop_ref = $1",
                &[
                    &z.shop_ref,
                    &kuerzen(&f.to_string(), 500),
                    &self.jetzt,
                    &WARTEN_MAX_S,
                ],
            )
            .map_err(db)?;
        self.b.fehler.push(format!("{}: {f}", z.shop_ref));
        Ok(self.weiter(f.stoppt_lauf()))
    }

    fn weiter(&self, stopp: bool) -> Result<(), Schluss> {
        // Reserve: one ticket needs at most three calls.
        if stopp || self.api.aufrufe.get() + 3 > AUFRUFE_JE_LAUF {
            Err(Schluss)
        } else {
            Ok(())
        }
    }

    fn vormerken(&mut self, shop_ref: &str, pruefen: bool) -> Result<(), String> {
        self.c
            .execute(
                "UPDATE aufgabe.ticket SET pruefen = $2 WHERE shop_ref = $1",
                &[&shop_ref, &pruefen],
            )
            .map_err(db)?;
        Ok(())
    }

    /// Reads tickets with a notification, and all others regularly.
    fn pruefen(&mut self) -> Schritt {
        let alt = self.jetzt - SignedDuration::from_hours(ABGLEICH_H);
        for z in zeilen(
            self.c,
            &format!(
                "t.it_ticket_id IS NOT NULL AND t.status <> 'geschlossen'
                 AND (t.pruefen OR t.geprueft IS NULL OR t.geprueft < '{alt}'::timestamptz)"
            ),
            self.jetzt,
        )? {
            let Some(id) = z.id.clone() else { continue };
            // First take the mark back, so that a notification during the call is not lost.
            self.vormerken(&z.shop_ref, false)?;
            let r = match self.api.lesen(&id, &z.shop_ref) {
                Ok(s) => self.anwenden(&z, &s)?,
                Err(f) => {
                    self.vormerken(&z.shop_ref, true)?;
                    self.fehlschlag(&z, &f)?
                }
            };
            if r.is_err() || self.weiter(false).is_err() {
                return Ok(Err(Schluss));
            }
        }
        Ok(Ok(()))
    }

    /// The state in the ticket system meets the state in the shop. Without a decision in the shop
    /// the ticket stays open: take back a scheduled closing, or create a follow-up ticket.
    fn anwenden(&mut self, z: &Zeile, s: &Stand) -> Schritt {
        eintragen(self.c, &z.shop_ref, s, self.jetzt)?;
        let offen: bool = self
            .c
            .query_one(
                "SELECT ticket_status = 'angelegt' FROM aufgabe.punkt WHERE nummer = $1",
                &[&z.punkt],
            )
            .map_err(db)?
            .get(0);
        if !offen {
            return Ok(Ok(()));
        }
        match s.status {
            Status::Erledigt => {
                match self.api.setzen(
                    &s.ticket_id,
                    &z.shop_ref,
                    "offen",
                    "Entscheidung im Shop fehlt. Der Shop hat das Ticket wieder geöffnet.",
                ) {
                    Ok(neu) => {
                        eintragen(self.c, &z.shop_ref, &neu, self.jetzt)?;
                        self.b.wieder_geoeffnet += 1;
                        Ok(Ok(()))
                    }
                    // Closed in the meantime: the next run reads it and creates the follow-up.
                    Err(f) if f.ist_geschlossen() => {
                        self.vormerken(&z.shop_ref, true)?;
                        Ok(Ok(()))
                    }
                    Err(f) => {
                        self.vormerken(&z.shop_ref, true)?;
                        self.fehlschlag(z, &f)
                    }
                }
            }
            Status::Geschlossen => {
                self.folgeticket(z)?;
                Ok(Ok(()))
            }
            _ => Ok(Ok(())),
        }
    }

    fn folgeticket(&mut self, z: &Zeile) -> Result<(), String> {
        let mut tx = self.c.transaction().map_err(db)?;
        // The lock on the point decides against a simultaneous decision in the shop.
        let n = tx
            .execute(
                "UPDATE aufgabe.punkt SET ticket_status = 'ausstehend'
                  WHERE nummer = $1 AND ticket_status = 'angelegt'",
                &[&z.punkt],
            )
            .map_err(db)?;
        if n == 1 {
            let g = z.generation + 1;
            tx.execute(
                "INSERT INTO aufgabe.ticket (shop_ref, punkt, generation, angelegt, geaendert)
                 VALUES ($1, $2, $3, $4, $4)",
                &[&format!("{}.{g}", z.punkt), &z.punkt, &g, &self.jetzt],
            )
            .map_err(db)?;
            self.b.folgetickets += 1;
        }
        tx.commit().map_err(db)
    }

    /// Marks the ticket as sent, if the point still needs one. After that a lost answer is safe.
    fn absenden(&mut self, z: &Zeile, zustand: &str) -> Result<bool, String> {
        let mut tx = self.c.transaction().map_err(db)?;
        let noetig = tx
            .query_opt(
                "SELECT 1 FROM aufgabe.punkt WHERE nummer = $1 AND ticket_status = $2 FOR UPDATE",
                &[&z.punkt, &zustand],
            )
            .map_err(db)?
            .is_some();
        if noetig {
            tx.execute(
                "UPDATE aufgabe.ticket SET gesendet = coalesce(gesendet, $2),
                        gemeldet_frist = $3, gemeldet_prioritaet = $4
                  WHERE shop_ref = $1",
                &[&z.shop_ref, &self.jetzt, &z.frist, &z.prioritaet.als_text()],
            )
            .map_err(db)?;
        }
        tx.commit().map_err(db)?;
        Ok(noetig)
    }

    fn anlegen(&mut self) -> Schritt {
        for z in zeilen(self.c, "p.ticket_status = 'ausstehend'", self.jetzt)? {
            if !self.absenden(&z, "ausstehend")? {
                continue;
            }
            let r = match self.api.anlegen(&z.shop_ref, &inhalt(&z, self.e)) {
                Ok(s) => {
                    eintragen(self.c, &z.shop_ref, &s, self.jetzt)?;
                    // A repeated `POST` can return a ticket that somebody has already closed.
                    if matches!(s.status, Status::Erledigt | Status::Geschlossen) {
                        self.vormerken(&z.shop_ref, true)?;
                    }
                    self.b.angelegt += 1;
                    self.weiter(false)
                }
                Err(f) => self.fehlschlag(&z, &f)?,
            };
            if r.is_err() {
                return Ok(Err(Schluss));
            }
        }
        Ok(Ok(()))
    }

    fn schliessen(&mut self) -> Schritt {
        for z in zeilen(self.c, "p.ticket_status = 'schliessen'", self.jetzt)? {
            let r = match self.eines_schliessen(&z)? {
                Ok(()) => {
                    self.b.abgeschlossen += 1;
                    self.weiter(false)
                }
                Err(f) => self.fehlschlag(&z, &f)?,
            };
            if r.is_err() {
                return Ok(Err(Schluss));
            }
        }
        Ok(Ok(()))
    }

    fn eines_schliessen(&mut self, z: &Zeile) -> Result<Result<(), Fehler>, String> {
        let id = match &z.id {
            Some(id) => id.clone(),
            // The answer to `POST` was lost: the same `shop_ref` returns the ticket.
            None => match self.api.anlegen(&z.shop_ref, &inhalt(z, self.e)) {
                Ok(s) => {
                    eintragen(self.c, &z.shop_ref, &s, self.jetzt)?;
                    s.ticket_id
                }
                Err(f) => return Ok(Err(f)),
            },
        };
        let (status, kommentar) = abschluss(z);
        let s = match self.api.setzen(&id, &z.shop_ref, status, &kommentar) {
            Err(f) if f.ist_geschlossen() => self.api.lesen(&id, &z.shop_ref),
            r => r,
        };
        let s = match s {
            Ok(s) => s,
            Err(f) => return Ok(Err(f)),
        };
        if !matches!(s.status, Status::Erledigt | Status::Geschlossen) {
            return Ok(Err(Fehler::Unklar(format!(
                "Status {} nach dem Abschluss",
                s.status.als_text()
            ))));
        }
        eintragen(self.c, &z.shop_ref, &s, self.jetzt)?;
        self.c
            .execute(
                "UPDATE aufgabe.punkt SET ticket_status = 'geschlossen'
                  WHERE nummer = $1 AND ticket_status = 'schliessen'",
                &[&z.punkt],
            )
            .map_err(db)?;
        Ok(Ok(()))
    }

    /// Deadline or priority changed: one comment (Ch. 48 §2.3).
    fn aenderungen(&mut self) -> Schritt {
        for z in zeilen(
            self.c,
            "p.ticket_status = 'angelegt' AND t.status NOT IN ('erledigt', 'geschlossen')
             AND (p.frist, p.prioritaet) IS DISTINCT FROM (t.gemeldet_frist, t.gemeldet_prioritaet)",
            self.jetzt,
        )? {
            let Some(id) = z.id.clone() else { continue };
            // Stored before sending: a comment with an unclear answer is not repeated, because the
            // ticket system would show it twice.
            self.gemeldet(&z.shop_ref, z.frist, Some(z.prioritaet.als_text()))?;
            let text = format!(
                "{}\nFrist: {}\nPriorität: {}",
                z.satz,
                z.frist.map_or_else(|| "keine".into(), zeitpunkt),
                z.prioritaet.als_text()
            );
            let r = match self.api.kommentieren(&id, &text) {
                Ok(()) => {
                    self.b.kommentare += 1;
                    self.weiter(false)
                }
                Err(f) => {
                    if !matches!(f, Fehler::Unklar(_)) {
                        self.gemeldet(
                            &z.shop_ref,
                            z.gemeldet_frist,
                            z.gemeldet_prioritaet.as_deref(),
                        )?;
                    }
                    if f.ist_geschlossen() {
                        self.vormerken(&z.shop_ref, true)?;
                        self.weiter(false)
                    } else {
                        self.fehlschlag(&z, &f)?
                    }
                }
            };
            if r.is_err() {
                return Ok(Err(Schluss));
            }
        }
        Ok(Ok(()))
    }

    fn gemeldet(
        &mut self,
        shop_ref: &str,
        frist: Option<Timestamp>,
        prioritaet: Option<&str>,
    ) -> Result<(), String> {
        self.c
            .execute(
                "UPDATE aufgabe.ticket SET gemeldet_frist = $2, gemeldet_prioritaet = $3
                  WHERE shop_ref = $1",
                &[&shop_ref, &frist, &prioritaet],
            )
            .map_err(db)?;
        Ok(())
    }

    /// Questions of the staff appear with the open point ([`anzeige`]). If the point is already
    /// decided, a new point is created, otherwise nobody would see the question.
    fn rueckfragen(&mut self) -> Result<(), String> {
        let mut tx = self.c.transaction().map_err(db)?;
        let datum = wien(self.jetzt).date();
        for r in tx
            .query(
                "SELECT m.id, m.event, m.daten->>'text', p.nummer, p.abgeschlossen IS NOT NULL,
                        t.it_ticket_id
                   FROM aufgabe.ticket_meldung m
                   LEFT JOIN aufgabe.ticket t ON t.shop_ref = m.shop_ref
                   LEFT JOIN aufgabe.punkt p ON p.nummer = t.punkt
                  WHERE m.verarbeitet IS NULL ORDER BY m.empfangen, m.id LIMIT 200
                    FOR UPDATE OF m SKIP LOCKED",
                &[],
            )
            .map_err(db)?
        {
            let id: String = r.get(0);
            if r.get::<_, &str>(1) == "ticket.antwort"
                && let Some(punkt) = r.get::<_, Option<String>>(3)
            {
                self.b.rueckfragen += 1;
                if r.get::<_, bool>(4) {
                    let ticket: String = r.get::<_, Option<String>>(5).unwrap_or_default();
                    crate::melden(
                        &mut tx,
                        &Meldung {
                            typ: Typ::Betrieb,
                            bezug: format!("TICKET:{ticket}"),
                            satz: format!(
                                "Rückfrage im IT-Ticket {ticket} zum abgeschlossenen Punkt {punkt}"
                            ),
                            frist: None,
                            prioritaet: Prioritaet::Normal,
                            daten: json!({"rueckfrage": r.get::<_, Option<String>>(2), "punkt": punkt}),
                        },
                        self.jetzt,
                        datum,
                    )?;
                }
            }
            tx.execute(
                "UPDATE aufgabe.ticket_meldung SET verarbeitet = $2 WHERE id = $1",
                &[&id, &self.jetzt],
            )
            .map_err(db)?;
        }
        tx.commit().map_err(db)
    }
}

/// What the page "Offene Punkte" shows next to a point.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Anzeige {
    pub it_ticket_id: Option<String>,
    pub link: Option<String>,
    /// State in the ticket system, `neu` until the first answer.
    pub status: String,
    /// Latest question of the staff.
    pub rueckfrage: Option<String>,
    pub fehler: Option<String>,
}

/// Ticket per open point, key = number of the point.
pub fn anzeige(
    c: &mut impl ppc_db::postgres::GenericClient,
) -> Result<HashMap<String, Anzeige>, String> {
    Ok(c.query(
        "SELECT p.nummer, p.it_ticket_id, l.link, t.status, t.fehler,
                (SELECT m.daten->>'text' FROM aufgabe.ticket_meldung m
                   JOIN aufgabe.ticket a ON a.shop_ref = m.shop_ref
                  WHERE a.punkt = p.nummer AND m.event = 'ticket.antwort'
                  ORDER BY m.empfangen DESC, m.id LIMIT 1)
           FROM aufgabe.punkt p
           JOIN LATERAL (SELECT * FROM aufgabe.ticket x WHERE x.punkt = p.nummer
                          ORDER BY x.generation DESC LIMIT 1) t ON true
           LEFT JOIN aufgabe.ticket l ON l.punkt = p.nummer AND l.it_ticket_id = p.it_ticket_id
          WHERE p.abgeschlossen IS NULL",
        &[],
    )
    .map_err(db)?
    .iter()
    .map(|r| {
        (
            r.get(0),
            Anzeige {
                it_ticket_id: r.get(1),
                link: r.get(2),
                status: r.get(3),
                fehler: r.get(4),
                rueckfrage: r.get(5),
            },
        )
    })
    .collect())
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used)]
    use super::*;

    fn punkt() -> Zeile {
        Zeile {
            shop_ref: "OP-2027-000001.2".into(),
            punkt: "OP-2027-000001".into(),
            generation: 2,
            id: None,
            typ: Typ::KeinLieferant,
            bezug: "ARTIKEL:A-000001/LAGER:pilgersdorf".into(),
            satz: "ä".repeat(300),
            frist: Some("2027-02-01T23:30:00Z".parse().unwrap()),
            prioritaet: Prioritaet::Kritisch,
            punkt_status: "erledigt".into(),
            daten: json!({"kundennummer": "K-7"}),
            entscheidung: "kunden_fragen".into(),
            grund: String::new(),
            bearbeiter: Some("wolfgang".into()),
            abgeschlossen: Some("2027-02-01T08:00:00Z".parse().unwrap()),
            vorgaenger: Some("27-0001".into()),
            gemeldet_frist: None,
            gemeldet_prioritaet: None,
        }
    }

    #[test]
    fn inhalt_haelt_die_grenzen_ein() {
        let e = Einstellung::neu("PPC-1", Some("https://admin.invalid/")).unwrap();
        let v = inhalt(&punkt(), &e);
        assert_eq!(v["betreff"].as_str().unwrap().chars().count(), 200);
        assert_eq!(v["prioritaet"], "P1");
        assert_eq!(v["kunde"]["nummer"], "K-7");
        assert_eq!(
            v["bezug"],
            json!({"art": "artikel", "id": "A-000001/LAGER:pilgersdorf",
                   "url": "https://admin.invalid/offene-punkte#OP-2027-000001"})
        );
        // Date in Vienna, not UTC.
        assert_eq!(v["fristhinweis"], "2027-02-02");
        assert!(v["text"].as_str().unwrap().contains("IT-Ticket 27-0001"));
        // Unusable customer number: number of the shop.
        let mut z = punkt();
        z.daten = json!({"kundennummer": "a@b"});
        assert_eq!(inhalt(&z, &e)["kunde"]["nummer"], "PPC-1");
        assert_eq!(
            abschluss(&z),
            (
                "erledigt",
                "Im Shop entschieden: kunden fragen, wolfgang, 01.02.2027 09:00".into()
            )
        );
    }

    #[test]
    fn nur_https_ausser_auf_diesem_rechner() {
        let neu = |u: &str| Api::neu(u, vec![b'x'; 32], None).is_ok();
        assert!(neu("https://tickets.invalid") && neu("http://127.0.0.1:8096/"));
        for u in [
            "http://tickets.invalid",
            "http://127.0.0.1.tickets.invalid",
            "https://tickets.invalid/pfad",
            "https://a@tickets.invalid",
            "https://",
            "tickets.invalid",
        ] {
            assert!(!neu(u), "{u}");
        }
        assert!(Api::neu("https://tickets.invalid", vec![b'x'; 31], None).is_err());
    }
}
