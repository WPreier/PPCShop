// Co-author: OpenAI Codex
//! Database processes (migration 0007): Maintain a catalogue, read price list (A-25), calculate
//! prices and publish or propose, share or discard proposals (A-26), check deadlines (O-94).
//!
//! Each function runs in the transaction of the caller and books its journal event in it: Data and
//! event come together or not at all (O-79). Rolls: price lists as `ppc_feed`, anything but
//! `ppc_core`.

use jiff::civil::Date;
use jiff::{SignedDuration, Timestamp};
use postgres::GenericClient;
use ppc_aufgabe::{self as aufgabe, Abschluss, Meldung, Prioritaet, Typ};
use ppc_db::journal::{self, Antrag};
use ppc_db::protokoll::{self, AdminAktion, Bestaetigung};
use ppc_journal::kanon;
use ppc_preis::kalkulation::{self, Kalkulation, Kosten, Regel, Rundung};
use ppc_preis::quelle::{self, Quelle};
use ppc_preis::schutz::{self, Entscheidung, Grund, Lage, NachFrist, Schwellen};
use ppc_preis::{Betrag, Bp, Cent};
use serde_json::{Value, json};
use uuid::Uuid;

use crate::artikel::{Artikel, Gruppe, Hersteller};
use crate::feed::{self, Format};
use crate::medien::{self, Medium};

/// Date and date of the expiry of the transaction.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Zeit {
    pub jetzt: Timestamp,
    pub datum: Date,
}

impl Zeit {
    /// Now, business date after Viennese time.
    pub fn jetzt() -> Zeit {
        let jetzt = Timestamp::now();
        let datum = jetzt
            .in_tz("Europe/Vienna")
            .map(|z| z.date())
            .unwrap_or_else(|_| jetzt.to_zoned_datetime(jiff::tz::TimeZone::UTC).date());
        Zeit { jetzt, datum }
    }
}

pub(crate) fn db(e: postgres::Error) -> String {
    e.as_db_error()
        .map(|d| d.message().to_string())
        .unwrap_or_else(|| e.to_string())
}

fn cent_text(c: Cent) -> String {
    c.0.to_string()
}

#[allow(clippy::too_many_arguments)]
pub(crate) fn buchen<C: GenericClient>(
    c: &mut C,
    typ: &str,
    referenz: &str,
    inhalt: &Value,
    actor: &str,
    datum: Date,
    docs: Vec<Vec<u8>>,
    refs: Option<Uuid>,
) -> Result<Uuid, String> {
    let a = Antrag {
        event_id: Uuid::new_v4(),
        typ: typ.into(),
        schema_version: 1,
        business_date: datum,
        actor: actor.into(),
        payload_kanon: kanon::kanonisch(inhalt).map_err(|e| e.to_string())?,
        geschaefts_ref: referenz.into(),
        vorgang_id: None,
        refs_event_id: refs,
        doc_sha256: docs,
    };
    journal::buchen(c, &a).map_err(db)?;
    Ok(a.event_id)
}

pub fn artikel_ref(nr: &str) -> String {
    format!("ARTIKEL:{nr}")
}

// ---------------------------------------------------------------- Stammdaten

pub fn hersteller_anlegen<C: GenericClient>(c: &mut C, h: &Hersteller) -> Result<(), String> {
    h.pruefen().map_err(|f| f.join("; "))?;
    let eu = h.eu_verantwortlich.as_ref();
    c.execute(
        "INSERT INTO katalog.hersteller (id, name, marke, land, postanschrift, email,
             eu_name, eu_land, eu_postanschrift, eu_email)
         VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, $10)",
        &[
            &h.id,
            &h.name,
            &h.marke,
            &h.land,
            &h.postanschrift,
            &h.email,
            &eu.map(|e| &e.name),
            &eu.map(|e| &e.land),
            &eu.and_then(|e| e.postanschrift.as_ref()),
            &eu.and_then(|e| e.email.as_ref()),
        ],
    )
    .map_err(db)?;
    Ok(())
}

pub fn gruppe_anlegen<C: GenericClient>(c: &mut C, g: &Gruppe) -> Result<(), String> {
    let bp = |b: Bp| i32::try_from(b.0).map_err(|_| "Prozentsatz zu groß".to_string());
    c.execute(
        "INSERT INTO katalog.artikelgruppe (id, name, aufschlag_bp, rabatt_bp, mindestaufschlag_bp, ust_bp, rundung)
         VALUES ($1, $2, $3, $4, $5, $6, $7)",
        &[
            &g.id,
            &g.name,
            &bp(g.aufschlag)?,
            &bp(g.rabatt)?,
            &bp(g.mindestaufschlag)?,
            &bp(g.ust)?,
            &g.rundung.name(),
        ],
    )
    .map_err(db)?;
    Ok(())
}

/// Supplier with category (100 preferred, 200 only if necessary, 300 avoid), feed interval in
/// minutes and format of price list.
pub fn lieferant_anlegen<C: GenericClient>(
    c: &mut C,
    id: &str,
    name: &str,
    kategorie: u16,
    intervall_min: i32,
    transport: Betrag,
    format: &Format,
) -> Result<(), String> {
    let f = serde_json::to_value(format).map_err(|e| e.to_string())?;
    c.execute(
        "INSERT INTO einkauf.lieferant (id, name, kategorie, intervall_min, transport_e4, format)
         VALUES ($1, $2, $3, $4, $5, $6)",
        &[
            &id,
            &name,
            &i16::try_from(kategorie).map_err(|_| "Kategorie zu groß")?,
            &intervall_min,
            &transport.0,
            &f,
        ],
    )
    .map_err(db)?;
    Ok(())
}

pub fn artikel_anlegen<C: GenericClient>(
    c: &mut C,
    a: &Artikel,
    actor: &str,
    z: &Zeit,
) -> Result<Uuid, String> {
    insert_sourced(c, a, actor, z, None, None)
}

/// Write supplier and batch in the same statement as the SKU.
pub fn insert_sourced<C: GenericClient>(
    c: &mut C,
    a: &Artikel,
    actor: &str,
    z: &Zeit,
    source: Option<&str>,
    batch: Option<&str>,
) -> Result<Uuid, String> {
    a.pruefen().map_err(|f| f.join("; "))?;
    let bp = |b: Option<Bp>| b.map(|x| i32::try_from(x.0).unwrap_or(i32::MAX));
    c.execute(
        "INSERT INTO katalog.artikel (artikelnummer, gtin, hersteller_id, mpn, name, beschreibung,
             gruppe_id, aufschlag_bp, produktrabatt_bp, mindestaufschlag_bp, zoll_e4, paketabgabe_e4,
             angelegt, geaendert,source_id,batch)
         VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, $10, $11, $12, $13, $13,$14,$15)",
        &[
            &a.artikelnummer,
            &a.gtin,
            &a.hersteller_id,
            &a.mpn,
            &a.name,
            &a.beschreibung,
            &a.gruppe_id,
            &bp(a.aufschlag),
            &i32::try_from(a.produktrabatt.0).map_err(|_| "Produktrabatt")?,
            &bp(a.mindestaufschlag),
            &a.zoll.0,
            &a.paketabgabe.0,
            &z.jetzt,&source,&batch,
        ],
    )
    .map_err(db)?;
    buchen(
        c,
        "ARTIKEL_ANGELEGT",
        &artikel_ref(&a.artikelnummer),
        &json!({
            "artikelnummer": a.artikelnummer,
            "gtin": a.gtin,
            "hersteller": a.hersteller_id,
            "mpn": a.mpn,
            "name": a.name,
            "gruppe": a.gruppe_id,
        }),
        actor,
        z.datum,
        Vec::new(),
        None,
    )
}

/// Status `entwurf` → `aktiv` → `ausgelaufen`. Only active articles get prices.
pub fn status_setzen<C: GenericClient>(
    c: &mut C,
    nr: &str,
    status: &str,
    actor: &str,
    z: &Zeit,
) -> Result<Uuid, String> {
    if status == "aktiv" {
        // Chapter 48 §3.1: Goods are only available if a warehouse rule is entered for each store.
        let fehlt: Vec<String> = c
            .query(
                "SELECT l.id FROM lager.lager l
                   JOIN katalog.artikel a ON a.artikelnummer = $1 AND a.art = 'ware'
                  WHERE l.aktiv AND l.verkauf
                    AND NOT EXISTS (SELECT 1 FROM lager.artikel_lagerregel r
                                     WHERE r.artikelnummer = $1 AND r.lager_id = l.id)
                  ORDER BY 1",
                &[&nr],
            )
            .map_err(db)?
            .iter()
            .map(|r| r.get(0))
            .collect();
        if !fehlt.is_empty() {
            return Err(format!(
                "Artikel {nr} nicht veröffentlichbar: Lagerregel fehlt für {}",
                fehlt.join(", ")
            ));
        }
        // Chapter 44 §1: red, expired or outdated evidence stops the publication. Without any
        // evidence the article can be shown, but the checkout refuses it.
        let lage = crate::nachweis::stand(c, nr, crate::nachweis::LAND, z.jetzt)?.lage;
        if lage.sperrt() && lage != crate::nachweis::Lage::Fehlt {
            return Err(format!(
                "Artikel {nr} nicht veröffentlichbar: {}",
                lage.text()
            ));
        }
    }
    let n = c
        .execute(
            "UPDATE katalog.artikel SET status = $2, geaendert = $3 WHERE artikelnummer = $1",
            &[&nr, &status, &z.jetzt],
        )
        .map_err(db)?;
    if n != 1 {
        return Err(format!("Artikel {nr} unbekannt"));
    }
    buchen(
        c,
        "ARTIKEL_GEAENDERT",
        &artikel_ref(nr),
        &json!({"artikelnummer": nr, "status": status}),
        actor,
        z.datum,
        Vec::new(),
        None,
    )
}

/// Weight and outer dimensions including packaging, as the article is shipped.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Versandmasse {
    pub gewicht_g: i32,
    pub laenge_mm: i32,
    pub breite_mm: i32,
    pub hoehe_mm: i32,
}

/// Sets weight and dimensions. The checkout needs them for the limits per order.
pub fn versandmasse_setzen<C: GenericClient>(
    c: &mut C,
    nr: &str,
    m: &Versandmasse,
    actor: &str,
    z: &Zeit,
) -> Result<Uuid, String> {
    let n = c
        .execute(
            "UPDATE katalog.artikel SET gewicht_g = $2, laenge_mm = $3, breite_mm = $4,
                    hoehe_mm = $5, geaendert = $6
              WHERE artikelnummer = $1",
            &[
                &nr,
                &m.gewicht_g,
                &m.laenge_mm,
                &m.breite_mm,
                &m.hoehe_mm,
                &z.jetzt,
            ],
        )
        .map_err(db)?;
    if n != 1 {
        return Err(format!("Artikel {nr} unbekannt"));
    }
    buchen(
        c,
        "ARTIKEL_GEAENDERT",
        &artikel_ref(nr),
        &json!({"artikelnummer": nr, "gewicht_g": m.gewicht_g, "laenge_mm": m.laenge_mm,
                "breite_mm": m.breite_mm, "hoehe_mm": m.hoehe_mm}),
        actor,
        z.datum,
        Vec::new(),
        None,
    )
}

/// Replaces all media of an article (up to 10 images and a 3D view). The Hashes are in `doc_sha256`
/// and go to the seal of the day.
pub fn medien_setzen<C: GenericClient>(
    c: &mut C,
    nr: &str,
    m: &[Medium],
    actor: &str,
    z: &Zeit,
) -> Result<Uuid, String> {
    medien::liste_pruefen(m)?;
    c.execute(
        "DELETE FROM katalog.medium WHERE artikelnummer = $1",
        &[&nr],
    )
    .map_err(db)?;
    for x in m {
        let (w, h) = x.masse.map_or((None, None), |(w, h)| {
            (i32::try_from(w).ok(), i32::try_from(h).ok())
        });
        c.execute(
            "INSERT INTO katalog.medium (artikelnummer, art, position, sha256, mime, bytes, breite, hoehe, alt_text)
             VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9)",
            &[
                &nr,
                &x.art.als_text(),
                &i16::from(x.position),
                &x.sha256.as_slice(),
                &x.mime,
                &i32::try_from(x.bytes).map_err(|_| "Datei zu groß")?,
                &w,
                &h,
                &x.alt_text,
            ],
        )
        .map_err(db)?;
    }
    c.execute(
        "UPDATE katalog.artikel SET geaendert = $2 WHERE artikelnummer = $1",
        &[&nr, &z.jetzt],
    )
    .map_err(db)?;
    let liste: Vec<Value> = m
        .iter()
        .map(|x| {
            json!({
                "art": x.art.als_text(),
                "position": x.position,
                "sha256": hex::encode(x.sha256),
                "mime": x.mime,
                "bytes": x.bytes.to_string(),
            })
        })
        .collect();
    buchen(
        c,
        "ARTIKEL_GEAENDERT",
        &artikel_ref(nr),
        &json!({"artikelnummer": nr, "medien": liste}),
        actor,
        z.datum,
        m.iter().map(|x| x.sha256.to_vec()).collect(),
        None,
    )
}

// ---------------------------------------------------------------- Einkauf

/// Result of a feed run.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Lauf {
    Uebernommen {
        id: Uuid,
        zeilen: usize,
        hinweise: Vec<String>,
    },
    /// Whole run discarded, old stand applies (A-25 FE).
    Verworfen { id: Uuid, gruende: Vec<String> },
}

/// Read a price list (Role) `ppc_feed`). A discarded run is recorded with reason; the offers will
/// remain unchanged.
pub fn preisliste_einlesen<C: GenericClient>(
    c: &mut C,
    lieferant: &str,
    daten: &[u8],
    z: &Zeit,
) -> Result<Lauf, String> {
    let zeile = c
        .query_opt(
            "SELECT format FROM einkauf.lieferant WHERE id = $1",
            &[&lieferant],
        )
        .map_err(db)?
        .ok_or_else(|| format!("Lieferant {lieferant} unbekannt"))?;
    let format: Format = serde_json::from_value(zeile.get::<_, Value>(0))
        .map_err(|e| format!("Format von {lieferant}: {e}"))?;
    let letzte: Option<i32> = c
        .query_opt(
            "SELECT zeilen FROM einkauf.lauf WHERE lieferant_id = $1 AND status = 'uebernommen'
              ORDER BY zeitpunkt DESC LIMIT 1",
            &[&lieferant],
        )
        .map_err(db)?
        .map(|r| r.get(0));
    let id = Uuid::new_v4();
    let referenz = format!("LIEFERANT:{lieferant}");
    match feed::einlesen(daten, &format, letzte.and_then(|l| usize::try_from(l).ok())) {
        Err(v) => {
            c.execute(
                "INSERT INTO einkauf.lauf (id, lieferant_id, zeitpunkt, datei_sha256, zeilen, status, grund)
                 VALUES ($1, $2, $3, $4, 0, 'verworfen', $5)",
                &[&id, &lieferant, &z.jetzt, &v.sha256.as_slice(), &v.text()],
            )
            .map_err(db)?;
            buchen(
                c,
                "PREISLISTE_VERWORFEN",
                &referenz,
                &json!({"lauf": id.to_string(), "lieferant": lieferant, "gruende": v.gruende}),
                "ppc-feed",
                z.datum,
                vec![v.sha256.to_vec()],
                None,
            )?;
            Ok(Lauf::Verworfen {
                id,
                gruende: v.gruende,
            })
        }
        Ok(p) => {
            let n = i32::try_from(p.zeilen.len()).map_err(|_| "zu viele Zeilen")?;
            c.execute(
                "INSERT INTO einkauf.lauf (id, lieferant_id, zeitpunkt, datei_sha256, zeilen, status)
                 VALUES ($1, $2, $3, $4, $5, 'uebernommen')",
                &[&id, &lieferant, &z.jetzt, &p.sha256.as_slice(), &n],
            )
            .map_err(db)?;
            let stmt = c
                .prepare(
                    "INSERT INTO einkauf.angebot (lieferant_id, haendlernummer, gtin, mpn, bezeichnung,
                         ek_netto_e4, zuschlaege_e4, bestand, lieferzeit_tage, stand, lauf_id)
                     VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, $10, $11)
                     ON CONFLICT (lieferant_id, haendlernummer) DO UPDATE SET
                         gtin = EXCLUDED.gtin, mpn = EXCLUDED.mpn, bezeichnung = EXCLUDED.bezeichnung,
                         ek_netto_e4 = EXCLUDED.ek_netto_e4, zuschlaege_e4 = EXCLUDED.zuschlaege_e4,
                         bestand = EXCLUDED.bestand, lieferzeit_tage = EXCLUDED.lieferzeit_tage,
                         stand = EXCLUDED.stand, lauf_id = EXCLUDED.lauf_id",
                )
                .map_err(db)?;
            for r in &p.zeilen {
                c.execute(
                    &stmt,
                    &[
                        &lieferant,
                        &r.haendlernummer,
                        &r.gtin,
                        &r.mpn,
                        &r.bezeichnung,
                        &r.ek_netto.0,
                        &r.zuschlaege.0,
                        &r.bestand,
                        &r.lieferzeit_tage,
                        &z.jetzt,
                        &id,
                    ],
                )
                .map_err(db)?;
            }
            buchen(
                c,
                "PREISLISTE_EINGELESEN",
                &referenz,
                &json!({
                    "lauf": id.to_string(),
                    "lieferant": lieferant,
                    "zeilen": p.zeilen.len().to_string(),
                    "hinweise": p.hinweise.len().to_string(),
                }),
                "ppc-feed",
                z.datum,
                vec![p.sha256.to_vec()],
                None,
            )?;
            Ok(Lauf::Uebernommen {
                id,
                zeilen: p.zeilen.len(),
                hinweise: p.hinweise,
            })
        }
    }
}

/// Creates unconfirmed assignments where GTIN or manufacturer number of an offer fits exactly one
/// item. Count only after confirmation.
pub fn zuordnungen_vorschlagen<C: GenericClient>(
    c: &mut C,
    lieferant: &str,
) -> Result<u64, String> {
    c.execute(
        "INSERT INTO einkauf.zuordnung (lieferant_id, haendlernummer, artikelnummer)
         SELECT a.lieferant_id, a.haendlernummer, min(k.artikelnummer)
           FROM einkauf.angebot a
           JOIN katalog.artikel k ON (a.gtin IS NOT NULL AND k.gtin = a.gtin)
                                  OR (a.mpn IS NOT NULL AND k.mpn = a.mpn)
          WHERE a.lieferant_id = $1 AND (k.source_id IS NULL OR k.source_id=a.lieferant_id)
          GROUP BY a.lieferant_id, a.haendlernummer
         HAVING count(DISTINCT k.artikelnummer) = 1
         ON CONFLICT DO NOTHING",
        &[&lieferant],
    )
    .map_err(db)
}

pub fn zuordnung_bestaetigen<C: GenericClient>(
    c: &mut C,
    lieferant: &str,
    haendlernummer: &str,
    nr: &str,
    admin: &str,
    z: &Zeit,
) -> Result<Uuid, String> {
    c.execute(
        "INSERT INTO einkauf.zuordnung (lieferant_id, haendlernummer, artikelnummer, bestaetigt, bestaetigt_von, bestaetigt_am)
         VALUES ($1, $2, $3, true, $4, $5)
         ON CONFLICT (lieferant_id, haendlernummer) DO UPDATE SET
             artikelnummer = EXCLUDED.artikelnummer, bestaetigt = true,
             bestaetigt_von = EXCLUDED.bestaetigt_von, bestaetigt_am = EXCLUDED.bestaetigt_am",
        &[&lieferant, &haendlernummer, &nr, &admin, &z.jetzt],
    )
    .map_err(db)?;
    buchen(
        c,
        "ZUORDNUNG_BESTAETIGT",
        &artikel_ref(nr),
        &json!({"artikelnummer": nr, "lieferant": lieferant, "haendlernummer": haendlernummer}),
        admin,
        z.datum,
        Vec::new(),
        None,
    )
}

// ---------------------------------------------------------------- Preise

/// Which resulted in a price run for an article.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Ergebnis {
    /// Article not active: no price.
    NichtAktiv,
    /// No approved, current, available supplier: "Currently not available."
    KeineQuelle,
    /// The number of the units is not calculated. B. EC 0): old status remains, task.
    NichtBerechenbar(String),
    Unveraendert,
    Veroeffentlicht {
        version: i64,
        brutto: Cent,
    },
    Vorgeschlagen {
        id: Uuid,
        brutto: Cent,
        gruende: Vec<Grund>,
    },
    /// Same proposal is already open.
    VorschlagBesteht {
        id: Uuid,
    },
}

#[derive(Debug, Clone)]
struct Aktuell {
    version: i64,
    brutto: Cent,
    netto: Cent,
    referenz: Cent,
    bestellbar: bool,
    sperrgrund: String,
}

fn aktuell_lesen<C: GenericClient>(c: &mut C, nr: &str) -> Result<Option<Aktuell>, String> {
    Ok(c.query_opt(
        "SELECT version, brutto_cent, netto_cent, referenz_brutto_cent, bestellbar, sperrgrund
               FROM preis.aktuell WHERE artikelnummer = $1",
        &[&nr],
    )
    .map_err(db)?
    .map(|r| Aktuell {
        version: r.get(0),
        brutto: Cent(r.get(1)),
        netto: Cent(r.get(2)),
        referenz: Cent(r.get(3)),
        bestellbar: r.get(4),
        sperrgrund: r.get(5),
    }))
}

fn rundung(t: &str) -> Rundung {
    match t {
        "komma90" => Rundung::Komma90,
        "cent" => Rundung::Cent,
        _ => Rundung::Neun90,
    }
}

/// Articles with rules and costs outside the supplier; blocks the line against simultaneous price
/// runs.
fn artikel_regel<C: GenericClient>(
    c: &mut C,
    nr: &str,
) -> Result<(String, Regel, Betrag, Betrag), String> {
    let r = c
        .query_opt(
            "SELECT k.status, coalesce(k.aufschlag_bp, g.aufschlag_bp), k.produktrabatt_bp,
                    g.rabatt_bp, coalesce(k.mindestaufschlag_bp, g.mindestaufschlag_bp),
                    g.ust_bp, g.rundung, k.zoll_e4, k.paketabgabe_e4
               FROM katalog.artikel k JOIN katalog.artikelgruppe g ON g.id = k.gruppe_id
              WHERE k.artikelnummer = $1
                FOR UPDATE OF k",
            &[&nr],
        )
        .map_err(db)?
        .ok_or_else(|| format!("Artikel {nr} unbekannt"))?;
    let bp = |i: usize| Bp(i64::from(r.get::<_, i32>(i)));
    Ok((
        r.get(0),
        Regel {
            aufschlag: bp(1),
            produktrabatt: bp(2),
            gruppenrabatt: bp(3),
            mindestaufschlag: bp(4),
            ust: bp(5),
            rundung: rundung(r.get(6)),
        },
        Betrag(r.get(7)),
        Betrag(r.get(8)),
    ))
}

/// All offers of related dealer items (also unconfirmed and outdated; the choice filters) with
/// costs per supplier.
pub fn quellen<C: GenericClient>(c: &mut C, nr: &str) -> Result<Vec<(Quelle, Kosten)>, String> {
    let zeilen = c
        .query(
            "SELECT z.lieferant_id, coalesce(ka.kategorie, l.kategorie), l.gesperrt, z.bestaetigt,
                    a.stand, l.intervall_min, a.bestand, a.lieferzeit_bestaetigt, a.lieferzeit_tage,
                    a.ek_netto_e4, a.zuschlaege_e4, a.rabatte_e4, l.transport_e4
               FROM einkauf.zuordnung z
               JOIN einkauf.angebot a ON a.lieferant_id = z.lieferant_id AND a.haendlernummer = z.haendlernummer
               JOIN einkauf.lieferant l ON l.id = z.lieferant_id
               LEFT JOIN einkauf.kategorie_artikel ka
                      ON ka.lieferant_id = z.lieferant_id AND ka.artikelnummer = z.artikelnummer
              WHERE z.artikelnummer = $1
              ORDER BY z.lieferant_id, z.haendlernummer",
            &[&nr],
        )
        .map_err(db)?;
    Ok(zeilen
        .iter()
        .map(|r| {
            let k = Kosten {
                ek_netto: Betrag(r.get(9)),
                zuschlaege: Betrag(r.get(10)),
                rabatte_boni: Betrag(r.get(11)),
                transport: Betrag(r.get(12)),
                ..Kosten::default()
            };
            let q = Quelle {
                lieferant: r.get(0),
                kategorie: u16::try_from(r.get::<_, i16>(1)).unwrap_or(u16::MAX),
                gesperrt: r.get(2),
                zuordnung_bestaetigt: r.get(3),
                stand: r.get(4),
                intervall: SignedDuration::from_mins(i64::from(r.get::<_, i32>(5))),
                bestand: i64::from(r.get::<_, i32>(6)),
                lieferzeit_bestaetigt: r.get(7),
                liefertage: u32::try_from(r.get::<_, i32>(8)).unwrap_or(365),
                effektiver_ek: k.effektiver_ek(),
                abgelehnt: false,
            };
            (q, k)
        })
        .collect())
}

fn bestellbarkeit_setzen<C: GenericClient>(
    c: &mut C,
    nr: &str,
    bestellbar: bool,
    grund: &str,
    actor: &str,
    z: &Zeit,
) -> Result<(), String> {
    let n = c
        .execute(
            "UPDATE preis.aktuell SET bestellbar = $2, sperrgrund = $3
              WHERE artikelnummer = $1 AND (bestellbar, sperrgrund) IS DISTINCT FROM ($2, $3)",
            &[&nr, &bestellbar, &grund],
        )
        .map_err(db)?;
    if n == 1 {
        buchen(
            c,
            "BESTELLBARKEIT_GEAENDERT",
            &artikel_ref(nr),
            &json!({"artikelnummer": nr, "bestellbar": bestellbar, "grund": grund}),
            actor,
            z.datum,
            Vec::new(),
            None,
        )?;
    }
    Ok(())
}

#[allow(clippy::too_many_arguments)]
fn veroeffentlichen<C: GenericClient>(
    c: &mut C,
    nr: &str,
    alt: Option<&Aktuell>,
    brutto: Cent,
    netto: Cent,
    ust: Bp,
    gestehung: Betrag,
    lieferant: Option<&str>,
    referenz: Cent,
    refs: Option<Uuid>,
    actor: &str,
    z: &Zeit,
) -> Result<i64, String> {
    let version = alt.map_or(1, |a| a.version + 1);
    let ev = buchen(
        c,
        "PREIS_VEROEFFENTLICHT",
        &artikel_ref(nr),
        &json!({
            "artikelnummer": nr,
            "version": version.to_string(),
            "brutto_cent": cent_text(brutto),
            "netto_cent": cent_text(netto),
            "ust_bp": ust.0.to_string(),
            "gestehung_e4": gestehung.0.to_string(),
            "lieferant": lieferant,
            "referenz_cent": cent_text(referenz),
        }),
        actor,
        z.datum,
        Vec::new(),
        refs,
    )?;
    c.execute(
        "INSERT INTO preis.aktuell (artikelnummer, version, brutto_cent, netto_cent, ust_bp, gestehung_e4,
             lieferant_id, referenz_brutto_cent, veroeffentlicht, event_id, bestellbar, sperrgrund)
         VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, $10, true, '')
         ON CONFLICT (artikelnummer) DO UPDATE SET
             version = EXCLUDED.version, brutto_cent = EXCLUDED.brutto_cent,
             netto_cent = EXCLUDED.netto_cent, ust_bp = EXCLUDED.ust_bp,
             gestehung_e4 = EXCLUDED.gestehung_e4, lieferant_id = EXCLUDED.lieferant_id,
             referenz_brutto_cent = EXCLUDED.referenz_brutto_cent,
             veroeffentlicht = EXCLUDED.veroeffentlicht, event_id = EXCLUDED.event_id,
             bestellbar = true, sperrgrund = ''",
        &[
            &nr,
            &version,
            &brutto.0,
            &netto.0,
            &i32::try_from(ust.0).map_err(|_| "USt")?,
            &gestehung.0,
            &lieferant,
            &referenz.0,
            &z.jetzt,
            &ev,
        ],
    )
    .map_err(db)?;
    c.execute(
        "INSERT INTO preis.verlauf (artikelnummer, version, ab, brutto_cent) VALUES ($1, $2, $3, $4)",
        &[&nr, &version, &z.jetzt, &brutto.0],
    )
    .map_err(db)?;
    Ok(version)
}

/// The Commission is not prepared to accept the amendments.
fn offenen_ersetzen<C: GenericClient>(
    c: &mut C,
    nr: &str,
    z: &Zeit,
) -> Result<Option<(Uuid, Timestamp, Cent)>, String> {
    let r = c
        .query_opt(
            "UPDATE preis.vorschlag SET status = 'ersetzt', entschieden_am = $2, entschieden_von = 'ppc-core'
              WHERE artikelnummer = $1 AND status = 'offen'
          RETURNING id, frist, brutto_cent",
            &[&nr, &z.jetzt],
        )
        .map_err(db)?;
    let Some(r) = r else { return Ok(None) };
    let id: Uuid = r.get(0);
    buchen(
        c,
        "PREIS_VERWORFEN",
        &artikel_ref(nr),
        &json!({"artikelnummer": nr, "vorschlag": id.to_string(), "grund": "ersetzt"}),
        "ppc-core",
        z.datum,
        Vec::new(),
        None,
    )?;
    Ok(Some((id, r.get(1), Cent(r.get(2)))))
}

fn punkt_hinfaellig<C: GenericClient>(c: &mut C, nr: &str, z: &Zeit) -> Result<(), String> {
    aufgabe::hinfaellig_falls_offen(
        c,
        Typ::Preisfreigabe,
        &artikel_ref(nr),
        "Preis wieder innerhalb der Schutzregel",
        z.jetzt,
        z.datum,
    )?;
    Ok(())
}

/// Price run for an article (A-25): supplier choice, calculation, protection rule, then publication
/// or proposal.
pub fn preis_berechnen<C: GenericClient>(
    c: &mut C,
    nr: &str,
    s: &Schwellen,
    z: &Zeit,
) -> Result<Ergebnis, String> {
    let (status, regel, zoll, paketabgabe) = artikel_regel(c, nr)?;
    if status != "aktiv" {
        return Ok(Ergebnis::NichtAktiv);
    }
    let alt = aktuell_lesen(c, nr)?;
    let liste = quellen(c, nr)?;
    let qs: Vec<Quelle> = liste.iter().map(|(q, _)| q.clone()).collect();
    let Some(wahl) = quelle::waehlen(&qs, z.jetzt, None) else {
        bestellbarkeit_setzen(c, nr, false, "keine_quelle", "ppc-core", z)?;
        return Ok(Ergebnis::KeineQuelle);
    };
    let i = qs.iter().position(|q| std::ptr::eq(q, wahl)).unwrap_or(0);
    let kosten = Kosten {
        zoll,
        paketabgabe,
        ..liste[i].1
    };
    let k: Kalkulation = match kalkulation::rechnen(&kosten, &regel) {
        Ok(k) => k,
        Err(e) => return Ok(Ergebnis::NichtBerechenbar(e.to_string())),
    };
    if let Some(a) = &alt
        && a.sperrgrund == "keine_quelle"
    {
        bestellbarkeit_setzen(c, nr, true, "", "ppc-core", z)?;
    }
    let lage = Lage {
        neu: k.brutto,
        aktuell: alt.as_ref().map(|a| a.brutto),
        referenz: alt.as_ref().map(|a| a.referenz),
        mindestaufschlag_erfuellt: kalkulation::mindestaufschlag_erfuellt(
            k.netto,
            k.gestehung,
            regel.mindestaufschlag,
        ),
    };
    match schutz::entscheiden(&lage, s) {
        Entscheidung::Unveraendert => {
            offenen_ersetzen(c, nr, z)?;
            punkt_hinfaellig(c, nr, z)?;
            if alt
                .as_ref()
                .is_some_and(|a| a.sperrgrund == "mindestaufschlag")
            {
                bestellbarkeit_setzen(c, nr, true, "", "ppc-core", z)?;
            }
            Ok(Ergebnis::Unveraendert)
        }
        Entscheidung::Automatisch => {
            offenen_ersetzen(c, nr, z)?;
            punkt_hinfaellig(c, nr, z)?;
            let referenz = alt.as_ref().map_or(k.brutto, |a| a.referenz);
            let version = veroeffentlichen(
                c,
                nr,
                alt.as_ref(),
                k.brutto,
                k.netto,
                regel.ust,
                k.gestehung,
                Some(&wahl.lieferant),
                referenz,
                None,
                "ppc-core",
                z,
            )?;
            Ok(Ergebnis::Veroeffentlicht {
                version,
                brutto: k.brutto,
            })
        }
        Entscheidung::Vorschlag(gruende) => {
            if let Some(r) = c
                .query_opt(
                    "SELECT id FROM preis.vorschlag
                      WHERE artikelnummer = $1 AND status = 'offen' AND brutto_cent = $2 AND gestehung_e4 = $3",
                    &[&nr, &k.brutto.0, &k.gestehung.0],
                )
                .map_err(db)?
            {
                return Ok(Ergebnis::VorschlagBesteht { id: r.get(0) });
            }
            // The deadline is starting from the first open proposal, otherwise it would start again
            // at any price update (O-94).
            let frist = offenen_ersetzen(c, nr, z)?
                .map(|(_, f, _)| f)
                .unwrap_or(z.jetzt + schutz::FREIGABE_FRIST)
                .min(z.jetzt + schutz::FREIGABE_FRIST);
            let id = Uuid::new_v4();
            let texte: Vec<String> = gruende.iter().map(Grund::text).collect();
            let ev = buchen(
                c,
                "PREIS_VORGESCHLAGEN",
                &artikel_ref(nr),
                &json!({
                    "artikelnummer": nr,
                    "vorschlag": id.to_string(),
                    "brutto_cent": cent_text(k.brutto),
                    "netto_cent": cent_text(k.netto),
                    "gestehung_e4": k.gestehung.0.to_string(),
                    "lieferant": wahl.lieferant,
                    "gruende": texte,
                    "frist": frist.to_string(),
                }),
                "ppc-core",
                z.datum,
                Vec::new(),
                None,
            )?;
            c.execute(
                "INSERT INTO preis.vorschlag (id, artikelnummer, angelegt, frist, brutto_cent, netto_cent,
                     gestehung_e4, lieferant_id, kalkulation, gruende, event_id)
                 VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, $10, $11)",
                &[
                    &id,
                    &nr,
                    &z.jetzt,
                    &frist,
                    &k.brutto.0,
                    &k.netto.0,
                    &k.gestehung.0,
                    &wahl.lieferant,
                    &serde_json::to_value(k).map_err(|e| e.to_string())?,
                    &serde_json::to_value(&gruende).map_err(|e| e.to_string())?,
                    &ev,
                ],
            )
            .map_err(db)?;
            // Chapter 48 §2: the open point "Price release" (one per article).
            aufgabe::melden(
                c,
                &Meldung {
                    typ: Typ::Preisfreigabe,
                    bezug: artikel_ref(nr),
                    satz: format!(
                        "Neuer Preis {} für {nr} braucht Freigabe: {}",
                        k.brutto,
                        texte.join("; ")
                    ),
                    frist: Some(frist),
                    prioritaet: Prioritaet::Normal,
                    daten: json!({"vorschlag": id.to_string(), "brutto_cent": cent_text(k.brutto)}),
                },
                z.jetzt,
                z.datum,
            )?;
            Ok(Ergebnis::Vorgeschlagen {
                id,
                brutto: k.brutto,
                gruende,
            })
        }
    }
}

/// Price run for all active items with confirmed assignment to a supplier (after a feed run).
pub fn preise_berechnen_lieferant<C: GenericClient>(
    c: &mut C,
    lieferant: &str,
    s: &Schwellen,
    z: &Zeit,
) -> Result<Vec<(String, Ergebnis)>, String> {
    let nrn: Vec<String> = c
        .query(
            "SELECT DISTINCT z.artikelnummer FROM einkauf.zuordnung z
               JOIN katalog.artikel k ON k.artikelnummer = z.artikelnummer
              WHERE z.lieferant_id = $1 AND k.status = 'aktiv' ORDER BY 1",
            &[&lieferant],
        )
        .map_err(db)?
        .iter()
        .map(|r| r.get(0))
        .collect();
    nrn.into_iter()
        .map(|nr| preis_berechnen(c, &nr, s, z).map(|e| (nr, e)))
        .collect()
}

/// He who releases or discards (Admin Level 3, chap. 41).
#[derive(Debug, Clone)]
pub struct Admin {
    pub name: String,
    pub bestaetigung: Bestaetigung,
    pub it_ticket_id: Option<String>,
}

struct Vorschlag {
    nr: String,
    brutto: Cent,
    netto: Cent,
    gestehung: Betrag,
    lieferant: Option<String>,
}

fn vorschlag_sperren<C: GenericClient>(c: &mut C, id: Uuid) -> Result<Vorschlag, String> {
    let r = c
        .query_opt(
            "SELECT artikelnummer, brutto_cent, netto_cent, gestehung_e4, lieferant_id, status
               FROM preis.vorschlag WHERE id = $1 FOR UPDATE",
            &[&id],
        )
        .map_err(db)?
        .ok_or("Vorschlag unbekannt")?;
    let status: String = r.get(5);
    if status != "offen" {
        return Err(format!("Vorschlag ist {status}, nicht offen"));
    }
    Ok(Vorschlag {
        nr: r.get(0),
        brutto: Cent(r.get(1)),
        netto: Cent(r.get(2)),
        gestehung: Betrag(r.get(3)),
        lieferant: r.get(4),
    })
}

fn punkt_erledigen<C: GenericClient>(
    c: &mut C,
    nr: &str,
    entscheidung: &str,
    a: &Admin,
    admin_ev: Uuid,
    z: &Zeit,
) -> Result<(), String> {
    if let Some(p) = aufgabe::offener(c, Typ::Preisfreigabe, &artikel_ref(nr))? {
        aufgabe::abschliessen(
            c,
            &p.nummer,
            &Abschluss::Erledigt {
                entscheidung: entscheidung.into(),
                admin: a.name.clone(),
                admin_event: Some(admin_ev),
            },
            z.jetzt,
            z.datum,
        )?;
    }
    Ok(())
}

fn admin_buchen<C: GenericClient>(
    c: &mut C,
    a: &Admin,
    aktion: &str,
    id: Uuid,
    v: &Vorschlag,
    z: &Zeit,
) -> Result<Uuid, String> {
    if !matches!(
        a.bestaetigung,
        Bestaetigung::Passkey | Bestaetigung::Freigabesitzung
    ) {
        return Err("Preisfreigabe ist Admin-Stufe 3: Passkey oder Freigabesitzung".into());
    }
    // The IT ticket ID of the open point belongs to each admin action (Ch. 48 §2.3).
    let ticket = match &a.it_ticket_id {
        Some(t) => Some(t.clone()),
        None => aufgabe::offener(c, Typ::Preisfreigabe, &artikel_ref(&v.nr))?
            .and_then(|p| p.it_ticket_id),
    };
    let g = protokoll::admin_aktion_buchen(
        c,
        &AdminAktion {
            admin: a.name.clone(),
            stufe: 3,
            aktion: aktion.into(),
            grund: "A-26 Preisfreigabe".into(),
            bestaetigung: a.bestaetigung,
            it_ticket_id: ticket,
            business_date: z.datum,
            geschaefts_ref: artikel_ref(&v.nr),
            details: json!({"vorschlag": id.to_string(), "brutto_cent": cent_text(v.brutto)}),
        },
    )?;
    c.query_one(
        "SELECT event_id FROM journal.ereignis WHERE seq = $1",
        &[&g.seq],
    )
    .map(|r| r.get(0))
    .map_err(db)
}

/// A-26: Release proposal. The price will be published and the new reference price for the ±5 %
/// rule.
pub fn vorschlag_freigeben<C: GenericClient>(
    c: &mut C,
    id: Uuid,
    a: &Admin,
    z: &Zeit,
) -> Result<i64, String> {
    let v = vorschlag_sperren(c, id)?;
    let ust = artikel_regel(c, &v.nr)?.1.ust;
    let admin_ev = admin_buchen(c, a, "preis.freigeben", id, &v, z)?;
    punkt_erledigen(c, &v.nr, "freigeben", a, admin_ev, z)?;
    let alt = aktuell_lesen(c, &v.nr)?;
    let version = veroeffentlichen(
        c,
        &v.nr,
        alt.as_ref(),
        v.brutto,
        v.netto,
        ust,
        v.gestehung,
        v.lieferant.as_deref(),
        v.brutto,
        Some(admin_ev),
        &a.name,
        z,
    )?;
    c.execute(
        "UPDATE preis.vorschlag SET status = 'freigegeben', entschieden_am = $2, entschieden_von = $3 WHERE id = $1",
        &[&id, &z.jetzt, &a.name],
    )
    .map_err(db)?;
    Ok(version)
}

/// A-26: Discard proposal. The old price remains; if the new purchase does not keep the minimum
/// surcharge, the article will not be available until a new price comes (O-94).
pub fn vorschlag_verwerfen<C: GenericClient>(
    c: &mut C,
    id: Uuid,
    a: &Admin,
    z: &Zeit,
) -> Result<(), String> {
    let v = vorschlag_sperren(c, id)?;
    let regel = artikel_regel(c, &v.nr)?.1;
    let admin_ev = admin_buchen(c, a, "preis.verwerfen", id, &v, z)?;
    punkt_erledigen(c, &v.nr, "verwerfen", a, admin_ev, z)?;
    c.execute(
        "UPDATE preis.vorschlag SET status = 'verworfen', entschieden_am = $2, entschieden_von = $3 WHERE id = $1",
        &[&id, &z.jetzt, &a.name],
    )
    .map_err(db)?;
    buchen(
        c,
        "PREIS_VERWORFEN",
        &artikel_ref(&v.nr),
        &json!({"artikelnummer": v.nr, "vorschlag": id.to_string(), "grund": "admin"}),
        &a.name,
        z.datum,
        Vec::new(),
        Some(admin_ev),
    )?;
    if let Some(alt) = aktuell_lesen(c, &v.nr)? {
        let ok = schutz::nach_frist(alt.netto, v.gestehung, regel.mindestaufschlag)
            == NachFrist::AlterPreisBleibt;
        if ok && alt.sperrgrund == "mindestaufschlag" {
            bestellbarkeit_setzen(c, &v.nr, true, "", &a.name, z)?;
        } else if !ok {
            bestellbarkeit_setzen(c, &v.nr, false, "mindestaufschlag", &a.name, z)?;
        }
    }
    Ok(())
}

/// O-94: Proposals after the deadline. If the old price does not keep the minimum surcharge with
/// the new purchase, the article will temporarily not be ordered. Result: the blocked articles.
pub fn fristen_pruefen<C: GenericClient>(c: &mut C, z: &Zeit) -> Result<Vec<String>, String> {
    let zeilen = c
        .query(
            "SELECT v.artikelnummer, v.gestehung_e4, a.netto_cent,
                    coalesce(k.mindestaufschlag_bp, g.mindestaufschlag_bp)
               FROM preis.vorschlag v
               JOIN preis.aktuell a ON a.artikelnummer = v.artikelnummer
               JOIN katalog.artikel k ON k.artikelnummer = v.artikelnummer
               JOIN katalog.artikelgruppe g ON g.id = k.gruppe_id
              WHERE v.status = 'offen' AND v.frist <= $1 AND a.bestellbar
              ORDER BY 1",
            &[&z.jetzt],
        )
        .map_err(db)?;
    let mut gesperrt = Vec::new();
    for r in &zeilen {
        let nr: String = r.get(0);
        let folge = schutz::nach_frist(
            Cent(r.get(2)),
            Betrag(r.get(1)),
            Bp(i64::from(r.get::<_, i32>(3))),
        );
        if folge == NachFrist::VoruebergehendNichtBestellbar {
            bestellbarkeit_setzen(c, &nr, false, "mindestaufschlag", "ppc-core", z)?;
            // Chapter 48 §2.5: Deadline expired → Priority increases.
            if let Some(p) = aufgabe::offener(c, Typ::Preisfreigabe, &artikel_ref(&nr))? {
                aufgabe::melden(
                    c,
                    &Meldung {
                        typ: Typ::Preisfreigabe,
                        bezug: p.bezug,
                        satz: format!(
                            "{} – Frist abgelaufen, vorübergehend nicht bestellbar",
                            p.satz
                        ),
                        frist: p.frist,
                        prioritaet: Prioritaet::Dringend,
                        daten: p.daten,
                    },
                    z.jetzt,
                    z.datum,
                )?;
            }
            gesperrt.push(nr);
        }
    }
    Ok(gesperrt)
}

/// Published price for shop and checkout.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Preisstand {
    pub version: i64,
    pub brutto: Cent,
    pub netto: Cent,
    pub bestellbar: bool,
    pub sperrgrund: String,
    /// Lowest price of the last 30 days (§ 9a PrAG).
    pub tiefstpreis_30_tage: Option<Cent>,
}

pub fn preis_lesen<C: GenericClient>(
    c: &mut C,
    nr: &str,
    jetzt: Timestamp,
) -> Result<Option<Preisstand>, String> {
    let Some(a) = aktuell_lesen(c, nr)? else {
        return Ok(None);
    };
    let verlauf: Vec<(Timestamp, Cent)> = c
        .query(
            "SELECT ab, brutto_cent FROM preis.verlauf WHERE artikelnummer = $1 AND ab <= $2",
            &[&nr, &jetzt],
        )
        .map_err(db)?
        .iter()
        .map(|r| (r.get(0), Cent(r.get(1))))
        .collect();
    Ok(Some(Preisstand {
        version: a.version,
        brutto: a.brutto,
        netto: a.netto,
        bestellbar: a.bestellbar,
        sperrgrund: a.sperrgrund,
        tiefstpreis_30_tage: ppc_preis::kondition::tiefstpreis_30_tage(&verlauf, jetzt),
    }))
}

/// Calculate an explicit ShopLab quote using the same rules as distributor feeds.
pub fn lab_quote<C: GenericClient>(
    c: &mut C,
    nr: &str,
    supplier: &str,
    cost: Betrag,
) -> Result<Kalkulation, String> {
    let (_, rule, zoll, paketabgabe) = artikel_regel(c, nr)?;
    let row = c
        .query_opt(
            "SELECT transport_e4 FROM einkauf.lieferant WHERE id=$1 AND NOT gesperrt",
            &[&supplier],
        )
        .map_err(db)?
        .ok_or("Supplier unavailable")?;
    if rule.ust != Bp(2000) {
        return Err("ShopLab uses 20% VAT".into());
    }
    let quote = kalkulation::rechnen(
        &Kosten {
            ek_netto: cost,
            zuschlaege: Betrag(0),
            rabatte_boni: Betrag(0),
            zoll,
            paketabgabe,
            transport: Betrag(row.get(0)),
        },
        &rule,
    )
    .map_err(|_| "Invalid quote")?;
    if quote.netto.0 <= 0
        || quote.brutto.0 > 100_000_000
        || !kalkulation::mindestaufschlag_erfuellt(
            quote.netto,
            quote.gestehung,
            rule.mindestaufschlag,
        )
    {
        return Err("Price out of range".into());
    }
    Ok(quote)
}
/// Requires a passkey-confirmed quote in the caller's transaction.
pub fn lab_publish<C: GenericClient>(
    c: &mut C,
    nr: &str,
    supplier: &str,
    quote: &Kalkulation,
    actor: &str,
    z: &Zeit,
) -> Result<i64, String> {
    let alt = aktuell_lesen(c, nr)?;
    veroeffentlichen(
        c,
        nr,
        alt.as_ref(),
        quote.brutto,
        quote.netto,
        Bp(2000),
        quote.gestehung,
        Some(supplier),
        quote.brutto,
        None,
        actor,
        z,
    )
}
