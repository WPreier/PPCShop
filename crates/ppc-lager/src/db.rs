// Co-author: OpenAI Codex
//! The database and journal (migration 0008) are the main sources of information.
//!
//! Each function runs in the transaction of the caller and books its event in it (O-79). Changes to
//! the inventory of an item are under a transaction lock per item, so that two reservations do not
//! get the same free inventory. Role: `ppc_core`.
//!
//! After each change of inventory, reservation or storage rule checked [`mindestlager_pruefen`] the
//! rule of the camp and sets the open point "Minimum camps were underwent with reordering proposal,
//! updated it or closed it as obsolete (Ch. 48 §2 and §3).

use jiff::Timestamp;
use postgres::GenericClient;
use ppc_aufgabe::{self as aufgabe, Abschluss, Gemeldet, Meldung, Typ};
use ppc_db::protokoll::{self, AdminAktion};
use ppc_katalog::db::{self as katalog, Admin, Zeit, artikel_ref};
use ppc_preis::quelle::{self, Quelle};
use serde_json::{Value, json};
use uuid::Uuid;

use crate::{Lagerregel, Verfuegbarkeit, mindestlager_lage, nachbestellmenge};

fn db(e: postgres::Error) -> String {
    e.as_db_error()
        .map(|d| d.message().to_string())
        .unwrap_or_else(|| e.to_string())
}

fn buchen<C: GenericClient>(
    c: &mut C,
    typ: &str,
    bezug: &str,
    inhalt: &Value,
    actor: &str,
    z: &Zeit,
    refs: Option<Uuid>,
) -> Result<Uuid, String> {
    let a = ppc_db::journal::Antrag {
        event_id: Uuid::new_v4(),
        typ: typ.into(),
        schema_version: 1,
        business_date: z.datum,
        actor: actor.into(),
        payload_kanon: ppc_journal::kanon::kanonisch(inhalt).map_err(|e| e.to_string())?,
        geschaefts_ref: bezug.into(),
        vorgang_id: None,
        refs_event_id: refs,
        doc_sha256: Vec::new(),
    };
    ppc_db::journal::buchen(c, &a).map_err(db)?;
    Ok(a.event_id)
}

/// Purchase of a minimum storage point.
pub fn lager_bezug(nr: &str, lager: &str) -> String {
    format!("ARTIKEL:{nr}/LAGER:{lager}")
}

/// Locks the inventory of an item for this transaction. Whoever needs several items (an order) locks
/// them first, sorted by number and before the first journal event, so that no two processes wait
/// for each other.
pub fn sperren<C: GenericClient>(c: &mut C, nr: &str) -> Result<(), String> {
    c.execute(
        "SELECT pg_advisory_xact_lock(hashtextextended('lager:' || $1, 0))",
        &[&nr],
    )
    .map_err(db)?;
    Ok(())
}

/// ADMIN_AKTION der Stufe 2 (Kap. 41 §4) mit IT-Ticket-ID; liefert die event_id.
#[allow(clippy::too_many_arguments)]
fn admin_aktion<C: GenericClient>(
    c: &mut C,
    a: &Admin,
    aktion: &str,
    grund: &str,
    bezug: &str,
    ticket: Option<String>,
    details: Value,
    z: &Zeit,
) -> Result<Uuid, String> {
    let g = protokoll::admin_aktion_buchen(
        c,
        &AdminAktion {
            admin: a.name.clone(),
            stufe: 2,
            aktion: aktion.into(),
            grund: grund.into(),
            bestaetigung: a.bestaetigung,
            it_ticket_id: a.it_ticket_id.clone().or(ticket),
            business_date: z.datum,
            geschaefts_ref: bezug.into(),
            details,
        },
    )?;
    c.query_one(
        "SELECT event_id FROM journal.ereignis WHERE seq = $1",
        &[&g.seq],
    )
    .map(|r| r.get(0))
    .map_err(db)
}

// ------------------------------------------------------------ Stammdaten

/// Other storage (Ch. 38); `verkauf = false` for a spare part depot.
pub fn lager_anlegen<C: GenericClient>(
    c: &mut C,
    id: &str,
    name: &str,
    verkauf: bool,
) -> Result<(), String> {
    c.execute(
        "INSERT INTO lager.lager (id, name, verkauf) VALUES ($1, $2, $3)",
        &[&id, &name, &verkauf],
    )
    .map_err(db)?;
    Ok(())
}

pub fn lagerort_anlegen<C: GenericClient>(
    c: &mut C,
    lager: &str,
    ort: &str,
    name: &str,
) -> Result<(), String> {
    c.execute(
        "INSERT INTO lager.lagerort (lager_id, id, name) VALUES ($1, $2, $3)",
        &[&lager, &ort, &name],
    )
    .map_err(db)?;
    Ok(())
}

/// Set the stock rule of an item for a store (admin level 2) and then check the minimum store.
pub fn lagerregel_setzen<C: GenericClient>(
    c: &mut C,
    nr: &str,
    lager: &str,
    regel: &Lagerregel,
    a: &Admin,
    z: &Zeit,
) -> Result<(), String> {
    regel.pruefen()?;
    let art: String = c
        .query_opt(
            "SELECT art FROM katalog.artikel WHERE artikelnummer = $1",
            &[&nr],
        )
        .map_err(db)?
        .ok_or_else(|| format!("Artikel {nr} unbekannt"))?
        .get(0);
    if art != "ware" {
        return Err(format!(
            "{nr} ist {art}: Dienstleistungen, Abos und Pakete haben keine Lagerregel"
        ));
    }
    sperren(c, nr)?;
    let (mindest, ziel, ve) = match *regel {
        Lagerregel::Mindestlager {
            mindest,
            ziel,
            verpackungseinheit,
        } => (mindest, Some(ziel), Some(verpackungseinheit)),
        Lagerregel::ExternGenuegt => (0, None, None),
    };
    let inhalt = json!({
        "artikelnummer": nr,
        "lager": lager,
        "art": regel.art(),
        "mindest": mindest,
        "ziel": ziel,
        "verpackungseinheit": ve,
    });
    let bezug = lager_bezug(nr, lager);
    let ticket = aufgabe::offener(c, Typ::Mindestlager, &bezug)?.and_then(|p| p.it_ticket_id);
    let ev = admin_aktion(
        c,
        a,
        "lager.regel",
        "Lagerregel je Artikel (Kap. 48 §3)",
        &artikel_ref(nr),
        ticket,
        inhalt.clone(),
        z,
    )?;
    c.execute(
        "INSERT INTO lager.artikel_lagerregel (artikelnummer, lager_id, art, mindest, ziel,
             verpackungseinheit, geaendert)
         VALUES ($1, $2, $3, $4, $5, $6, $7)
         ON CONFLICT (artikelnummer, lager_id) DO UPDATE
            SET art = EXCLUDED.art, mindest = EXCLUDED.mindest, ziel = EXCLUDED.ziel,
                verpackungseinheit = EXCLUDED.verpackungseinheit, geaendert = EXCLUDED.geaendert",
        &[&nr, &lager, &regel.art(), &mindest, &ziel, &ve, &z.jetzt],
    )
    .map_err(db)?;
    buchen(
        c,
        "LAGERREGEL_GEAENDERT",
        &artikel_ref(nr),
        &inhalt,
        &a.name,
        z,
        Some(ev),
    )?;
    mindestlager_pruefen(c, nr, z)?;
    Ok(())
}

pub fn lagerregel_lesen<C: GenericClient>(
    c: &mut C,
    nr: &str,
    lager: &str,
) -> Result<Option<Lagerregel>, String> {
    Ok(c.query_opt(
        "SELECT art, mindest, ziel, verpackungseinheit FROM lager.artikel_lagerregel
          WHERE artikelnummer = $1 AND lager_id = $2",
        &[&nr, &lager],
    )
    .map_err(db)?
    .map(|r| {
        if r.get::<_, String>(0) == "mindestlager" {
            Lagerregel::Mindestlager {
                mindest: r.get(1),
                ziel: r.get::<_, Option<i32>>(2).unwrap_or(0),
                verpackungseinheit: r.get::<_, Option<i32>>(3).unwrap_or(1),
            }
        } else {
            Lagerregel::ExternGenuegt
        }
    }))
}

// ------------------------------------------------------------ Bestand

/// Stock, bound (reservations and fixed assignments) and free per warehouse.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Stand {
    pub lager: String,
    pub bestand: i64,
    pub gebunden: i64,
    pub verkauf: bool,
}

impl Stand {
    /// Free stock; after a stock correction under reservations never negative.
    pub fn frei(&self) -> i64 {
        (self.bestand - self.gebunden).max(0)
    }
}

/// Stock per active stock.
pub fn stand<C: GenericClient>(c: &mut C, nr: &str) -> Result<Vec<Stand>, String> {
    Ok(c.query(
        "SELECT l.id, l.verkauf,
                coalesce((SELECT sum(menge) FROM lager.bestand b
                           WHERE b.artikelnummer = $1 AND b.lager_id = l.id), 0)::bigint,
                coalesce((SELECT sum(menge) FROM lager.reservierung r
                           WHERE r.artikelnummer = $1 AND r.lager_id = l.id AND r.status = 'aktiv'), 0)::bigint
           FROM lager.lager l WHERE l.aktiv ORDER BY l.id",
        &[&nr],
    )
    .map_err(db)?
    .iter()
    .map(|r| Stand {
        lager: r.get(0),
        verkauf: r.get(1),
        bestand: r.get(2),
        gebunden: r.get(3),
    })
    .collect())
}

/// Free own inventory over all sales warehouses (K-07).
pub fn frei<C: GenericClient>(c: &mut C, nr: &str) -> Result<i64, String> {
    Ok(stand(c, nr)?
        .iter()
        .filter(|s| s.verkauf)
        .map(Stand::frei)
        .sum())
}

fn bestand_aendern<C: GenericClient>(
    c: &mut C,
    nr: &str,
    lager: &str,
    ort: &str,
    delta: i32,
    z: &Zeit,
) -> Result<i32, String> {
    let r = c
        .query_one(
            "INSERT INTO lager.bestand (artikelnummer, lager_id, lagerort, menge, geaendert)
             VALUES ($1, $2, $3, greatest($4, 0), $5)
             ON CONFLICT (artikelnummer, lager_id, lagerort) DO UPDATE
                SET menge = lager.bestand.menge + $4, geaendert = $5
             RETURNING menge, xmax = 0",
            &[&nr, &lager, &ort, &delta, &z.jetzt],
        )
        .map_err(|e| {
            let t = db(e);
            if t.contains("bestand_menge_check") {
                format!("{nr}: am Lagerort {lager}/{ort} ist nicht genug Bestand")
            } else {
                t
            }
        })?;
    let neu: i32 = r.get(0);
    let eingefuegt: bool = r.get(1);
    if eingefuegt && delta < 0 {
        return Err(format!("{nr}: am Lagerort {lager}/{ort} ist kein Bestand"));
    }
    Ok(neu)
}

/// A receipt of goods (Ch. 38 "Entry").
#[derive(Debug, Clone)]
pub struct Eingang {
    pub artikelnummer: String,
    pub lager: String,
    pub lagerort: String,
    pub menge: i32,
    /// Supplier order, the open quantity of which is decreasing.
    pub bestellung: Option<Uuid>,
    /// Inspector and note of the entrance check.
    pub kontrolleur: String,
    pub anmerkung: String,
}

/// Bay a goods receipt (WARENEINGANG) and check the minimum stock.
pub fn wareneingang<C: GenericClient>(c: &mut C, e: &Eingang, z: &Zeit) -> Result<Uuid, String> {
    if e.menge <= 0 {
        return Err("Menge muss positiv sein".into());
    }
    sperren(c, &e.artikelnummer)?;
    if let Some(b) = e.bestellung {
        let n = c
            .execute(
                "UPDATE einkauf.bestellung
                    SET offen = greatest(offen - $2, 0),
                        status = CASE WHEN offen - $2 <= 0 THEN 'abgeschlossen' ELSE status END
                  WHERE id = $1 AND artikelnummer = $3 AND status IN ('angelegt', 'bestellt')",
                &[&b, &e.menge, &e.artikelnummer],
            )
            .map_err(db)?;
        if n != 1 {
            return Err(format!(
                "Bestellung {b} ist nicht offen oder für einen anderen Artikel"
            ));
        }
    }
    let neu = bestand_aendern(c, &e.artikelnummer, &e.lager, &e.lagerort, e.menge, z)?;
    let ev = buchen(
        c,
        "WARENEINGANG",
        &artikel_ref(&e.artikelnummer),
        &json!({
            "artikelnummer": e.artikelnummer,
            "lager": e.lager,
            "lagerort": e.lagerort,
            "menge": e.menge,
            "bestand_ort": neu,
            "bestellung": e.bestellung.map(|b| b.to_string()),
            "kontrolleur": e.kontrolleur,
            "anmerkung": e.anmerkung,
        }),
        &e.kontrolleur,
        z,
        None,
    )?;
    mindestlager_pruefen(c, &e.artikelnummer, z)?;
    Ok(ev)
}

/// Bestandskorrektur auf eine gezählte Menge (Admin-Stufe 2, BESTAND_KORRIGIERT).
#[allow(clippy::too_many_arguments)]
pub fn bestand_korrigieren<C: GenericClient>(
    c: &mut C,
    nr: &str,
    lager: &str,
    ort: &str,
    neu: i32,
    grund: &str,
    a: &Admin,
    z: &Zeit,
) -> Result<Uuid, String> {
    if neu < 0 {
        return Err("Menge darf nicht negativ sein".into());
    }
    if grund.trim().is_empty() {
        return Err("Grund fehlt".into());
    }
    sperren(c, nr)?;
    let alt: i32 = c
        .query_opt(
            "SELECT menge FROM lager.bestand WHERE artikelnummer = $1 AND lager_id = $2 AND lagerort = $3",
            &[&nr, &lager, &ort],
        )
        .map_err(db)?
        .map_or(0, |r| r.get(0));
    let inhalt = json!({
        "artikelnummer": nr, "lager": lager, "lagerort": ort,
        "alt": alt, "neu": neu, "differenz": neu - alt, "grund": grund,
    });
    let admin_ev = admin_aktion(
        c,
        a,
        "lager.korrektur",
        grund,
        &artikel_ref(nr),
        None,
        inhalt.clone(),
        z,
    )?;
    bestand_aendern(c, nr, lager, ort, neu - alt, z)?;
    let ev = buchen(
        c,
        "BESTAND_KORRIGIERT",
        &artikel_ref(nr),
        &inhalt,
        &a.name,
        z,
        Some(admin_ev),
    )?;
    mindestlager_pruefen(c, nr, z)?;
    Ok(ev)
}

/// Result of a relocation.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Umlagerung {
    /// Innerhalb eines Lagers sofort umgebucht (UMLAGERUNG).
    Direkt,
    /// Between lorry: on the move, not available for sale (UMLAGERUNG_START, LAG-01).
    Unterwegs(Uuid),
}

/// Stored `menge` from (camp, place) to (camp, place) Reserved goods cannot leave the warehouse.
#[allow(clippy::too_many_arguments)]
pub fn umlagern<C: GenericClient>(
    c: &mut C,
    nr: &str,
    von: (&str, &str),
    nach: (&str, &str),
    menge: i32,
    actor: &str,
    z: &Zeit,
) -> Result<Umlagerung, String> {
    if menge <= 0 {
        return Err("Menge muss positiv sein".into());
    }
    sperren(c, nr)?;
    if von.0 != nach.0 {
        let s = stand(c, nr)?;
        let frei = s.iter().find(|s| s.lager == von.0).map_or(0, Stand::frei);
        if i64::from(menge) > frei {
            return Err(format!(
                "{nr}: im Lager {} sind nur {frei} Stück frei (Rest reserviert)",
                von.0
            ));
        }
    }
    bestand_aendern(c, nr, von.0, von.1, -menge, z)?;
    let inhalt = json!({
        "artikelnummer": nr, "menge": menge,
        "von_lager": von.0, "von_ort": von.1, "nach_lager": nach.0, "nach_ort": nach.1,
    });
    if von.0 == nach.0 {
        bestand_aendern(c, nr, nach.0, nach.1, menge, z)?;
        buchen(c, "UMLAGERUNG", &artikel_ref(nr), &inhalt, actor, z, None)?;
        return Ok(Umlagerung::Direkt);
    }
    let id = Uuid::new_v4();
    c.execute(
        "INSERT INTO lager.umlagerung (id, artikelnummer, von_lager, von_ort, nach_lager, nach_ort, menge, start)
         VALUES ($1, $2, $3, $4, $5, $6, $7, $8)",
        &[&id, &nr, &von.0, &von.1, &nach.0, &nach.1, &menge, &z.jetzt],
    )
    .map_err(db)?;
    let mut inhalt = inhalt;
    inhalt["umlagerung"] = json!(id.to_string());
    buchen(
        c,
        "UMLAGERUNG_START",
        &artikel_ref(nr),
        &inhalt,
        actor,
        z,
        None,
    )?;
    mindestlager_pruefen(c, nr, z)?;
    Ok(Umlagerung::Unterwegs(id))
}

/// Eingang einer Umlagerung am Ziel (UMLAGERUNG_EINGANG mit Scan).
pub fn umlagerung_eingang<C: GenericClient>(
    c: &mut C,
    id: Uuid,
    actor: &str,
    z: &Zeit,
) -> Result<(), String> {
    let r = c
        .query_opt(
            "SELECT artikelnummer, nach_lager, nach_ort, menge FROM lager.umlagerung
              WHERE id = $1 AND status = 'unterwegs' FOR UPDATE",
            &[&id],
        )
        .map_err(db)?
        .ok_or("Umlagerung unbekannt oder schon eingegangen")?;
    let (nr, lager, ort, menge): (String, String, String, i32) =
        (r.get(0), r.get(1), r.get(2), r.get(3));
    sperren(c, &nr)?;
    bestand_aendern(c, &nr, &lager, &ort, menge, z)?;
    c.execute(
        "UPDATE lager.umlagerung SET status = 'eingegangen', eingang = $2 WHERE id = $1",
        &[&id, &z.jetzt],
    )
    .map_err(db)?;
    buchen(
        c,
        "UMLAGERUNG_EINGANG",
        &artikel_ref(&nr),
        &json!({"umlagerung": id.to_string(), "artikelnummer": nr, "lager": lager,
                "lagerort": ort, "menge": menge}),
        actor,
        z,
        None,
    )?;
    mindestlager_pruefen(c, &nr, z)?;
    Ok(())
}

/// Volume on the way between lorry (not available but in inventory value).
pub fn unterwegs<C: GenericClient>(c: &mut C, nr: &str) -> Result<i64, String> {
    Ok(c.query_one(
        "SELECT coalesce(sum(menge), 0)::bigint FROM lager.umlagerung
          WHERE artikelnummer = $1 AND status = 'unterwegs'",
        &[&nr],
    )
    .map_err(db)?
    .get(0))
}

// ------------------------------------------------------------ Reservierungen

/// Result of a reservation.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Reserviert {
    /// A reservation per warehouse from which stock comes.
    pub ids: Vec<Uuid>,
    /// Reserved from own stock.
    pub eigen: i64,
    /// Rest that needs to be procured (A-13).
    pub zu_beschaffen: i64,
}

/// Reserves your own inventory for a process (Order button, chap. 47 step 4), each reservation with
/// expiration (G-04). If the free stock is not sufficient, the rest is reported as "to be
/// procured". For several sales agents, the first thing that comes with the most free stock (the
/// choice of warehouse by way of customer is followed in week 20, chap. 38).
pub fn reservieren<C: GenericClient>(
    c: &mut C,
    nr: &str,
    menge: i64,
    bezug: &str,
    ablauf: Timestamp,
    z: &Zeit,
) -> Result<Reserviert, String> {
    if menge <= 0 {
        return Err("Menge muss positiv sein".into());
    }
    if ablauf <= z.jetzt {
        return Err("Ablauf liegt nicht in der Zukunft".into());
    }
    sperren(c, nr)?;
    let mut laeger: Vec<Stand> = stand(c, nr)?.into_iter().filter(|s| s.verkauf).collect();
    laeger.sort_by(|a, b| b.frei().cmp(&a.frei()).then(a.lager.cmp(&b.lager)));
    let mut rest = menge;
    let mut ids = Vec::new();
    for l in laeger {
        if rest == 0 {
            break;
        }
        let teil = rest.min(l.frei());
        if teil <= 0 {
            continue;
        }
        let id = Uuid::new_v4();
        let ev = buchen(
            c,
            "RESERVIERUNG_ANGELEGT",
            &artikel_ref(nr),
            &json!({"reservierung": id.to_string(), "artikelnummer": nr, "lager": l.lager,
                    "menge": teil, "bezug": bezug, "ablauf": ablauf.to_string()}),
            "ppc-core",
            z,
            None,
        )?;
        let teil32 = i32::try_from(teil).map_err(|_| "Menge zu groß")?;
        c.execute(
            "INSERT INTO lager.reservierung (id, artikelnummer, lager_id, menge, bezug, ablauf,
                 angelegt, geaendert, event_id)
             VALUES ($1, $2, $3, $4, $5, $6, $7, $7, $8)",
            &[&id, &nr, &l.lager, &teil32, &bezug, &ablauf, &z.jetzt, &ev],
        )
        .map_err(db)?;
        ids.push(id);
        rest -= teil;
    }
    if !ids.is_empty() {
        mindestlager_pruefen(c, nr, z)?;
    }
    Ok(Reserviert {
        ids,
        eigen: menge - rest,
        zu_beschaffen: rest,
    })
}

/// Order accepted: the reservation is fixed without expiration (Ch. 47 "OK").
pub fn reservierung_fest<C: GenericClient>(c: &mut C, id: Uuid, z: &Zeit) -> Result<(), String> {
    let r = c
        .query_opt(
            "UPDATE lager.reservierung SET art = 'zuordnung', ablauf = NULL, geaendert = $2
              WHERE id = $1 AND status = 'aktiv' AND art = 'reservierung'
          RETURNING artikelnummer, event_id",
            &[&id, &z.jetzt],
        )
        .map_err(db)?
        .ok_or("Reservierung nicht aktiv")?;
    let nr: String = r.get(0);
    buchen(
        c,
        "RESERVIERUNG_FEST",
        &artikel_ref(&nr),
        &json!({"reservierung": id.to_string(), "artikelnummer": nr}),
        "ppc-core",
        z,
        Some(r.get(1)),
    )?;
    Ok(())
}

fn freigeben<C: GenericClient>(
    c: &mut C,
    id: Uuid,
    status: &str,
    grund: &str,
    actor: &str,
    z: &Zeit,
) -> Result<String, String> {
    let r = c
        .query_opt(
            "UPDATE lager.reservierung SET status = $2, grund = $3, geaendert = $4
              WHERE id = $1 AND status = 'aktiv'
          RETURNING artikelnummer, event_id, menge",
            &[&id, &status, &grund, &z.jetzt],
        )
        .map_err(db)?
        .ok_or("Reservierung nicht aktiv")?;
    let nr: String = r.get(0);
    buchen(
        c,
        "RESERVIERUNG_FREIGEGEBEN",
        &artikel_ref(&nr),
        &json!({"reservierung": id.to_string(), "artikelnummer": nr, "menge": r.get::<_, i32>(2),
                "grund": grund}),
        actor,
        z,
        Some(r.get(1)),
    )?;
    Ok(nr)
}

/// Frees a reservation or assignment (return, cancellation, extinction).
pub fn reservierung_freigeben<C: GenericClient>(
    c: &mut C,
    id: Uuid,
    grund: &str,
    actor: &str,
    z: &Zeit,
) -> Result<(), String> {
    let nr: String = c
        .query_opt(
            "SELECT artikelnummer FROM lager.reservierung WHERE id = $1",
            &[&id],
        )
        .map_err(db)?
        .ok_or("Reservierung unbekannt")?
        .get(0);
    sperren(c, &nr)?;
    freigeben(c, id, "freigegeben", grund, actor, z)?;
    mindestlager_pruefen(c, &nr, z)?;
    Ok(())
}

/// Active reservations and fixed assignments of a process, sorted by item: (id, item).
pub fn reservierungen_zu<C: GenericClient>(
    c: &mut C,
    bezug: &str,
) -> Result<Vec<(Uuid, String)>, String> {
    Ok(c.query(
        "SELECT id, artikelnummer FROM lager.reservierung
          WHERE bezug = $1 AND status = 'aktiv' ORDER BY artikelnummer, id",
        &[&bezug],
    )
    .map_err(db)?
    .iter()
    .map(|r| (r.get(0), r.get(1)))
    .collect())
}

/// Moves the expiry of all reservations of a process, e.g. when a second approval follows (A-08).
pub fn reservierungen_verlaengern<C: GenericClient>(
    c: &mut C,
    bezug: &str,
    ablauf: Timestamp,
    z: &Zeit,
) -> Result<(), String> {
    c.execute(
        "UPDATE lager.reservierung SET ablauf = $2, geaendert = $3
          WHERE bezug = $1 AND status = 'aktiv' AND art = 'reservierung'",
        &[&bezug, &ablauf, &z.jetzt],
    )
    .map_err(db)?;
    Ok(())
}

/// Timetable (G-04): Release expired reservations. Result: their ids.
pub fn reservierungen_ablaufen<C: GenericClient>(c: &mut C, z: &Zeit) -> Result<Vec<Uuid>, String> {
    let faellig: Vec<(Uuid, String)> = c
        .query(
            "SELECT id, artikelnummer FROM lager.reservierung
              WHERE status = 'aktiv' AND art = 'reservierung' AND ablauf <= $1
              ORDER BY artikelnummer, id",
            &[&z.jetzt],
        )
        .map_err(db)?
        .iter()
        .map(|r| (r.get(0), r.get(1)))
        .collect();
    let mut frei = Vec::new();
    let mut artikel: Vec<String> = Vec::new();
    for (id, nr) in faellig {
        sperren(c, &nr)?;
        freigeben(c, id, "abgelaufen", "Ablauf (G-04)", "ppc-core", z)?;
        frei.push(id);
        if !artikel.contains(&nr) {
            artikel.push(nr);
        }
    }
    for nr in artikel {
        mindestlager_pruefen(c, &nr, z)?;
    }
    Ok(frei)
}

// ------------------------------------------------------------ Verfügbarkeit

/// K-07 for an article of the kind "Ware".
pub fn verfuegbarkeit<C: GenericClient>(
    c: &mut C,
    nr: &str,
    z: &Zeit,
) -> Result<Verfuegbarkeit, String> {
    let r = c
        .query_opt(
            "SELECT a.status, a.art, p.bestellbar, p.sperrgrund
               FROM katalog.artikel a LEFT JOIN preis.aktuell p ON p.artikelnummer = a.artikelnummer
              WHERE a.artikelnummer = $1",
            &[&nr],
        )
        .map_err(db)?
        .ok_or_else(|| format!("Artikel {nr} unbekannt"))?;
    let (status, art): (String, String) = (r.get(0), r.get(1));
    let bestellbar: Option<bool> = r.get(2);
    let sperrgrund: Option<String> = r.get(3);
    if art != "ware" {
        return Err(format!(
            "{nr} ist {art}: Verfügbarkeit nur für Ware (Pakete erben sie von den Bestandteilen)"
        ));
    }
    if status != "aktiv" || bestellbar.is_none() {
        return Ok(Verfuegbarkeit::NichtImVerkauf);
    }
    // „keine_quelle“ ist keine Sperre, sondern Folge der Lieferantenlage:
    // die rechnet K-07 selbst (mit eigenem Bestand bleibt der Artikel bestellbar).
    let sperre = match (bestellbar, sperrgrund.as_deref()) {
        (Some(false), Some(g)) if g != "keine_quelle" => Some(g.to_string()),
        _ => None,
    };
    let frei = frei(c, nr)?;
    let quellen: Vec<Quelle> = katalog::quellen(c, nr)?
        .into_iter()
        .map(|(q, _)| q)
        .collect();
    Ok(crate::verfuegbarkeit(
        frei,
        &quellen,
        sperre.as_deref(),
        z.jetzt,
    ))
}

// ------------------------------------------------------------ Mindestlager

fn offen_bestellt<C: GenericClient>(c: &mut C, nr: &str, lager: &str) -> Result<i64, String> {
    Ok(c.query_one(
        "SELECT coalesce(sum(offen), 0)::bigint FROM einkauf.bestellung
          WHERE artikelnummer = $1 AND lager_id = $2 AND status IN ('angelegt', 'bestellt')",
        &[&nr, &lager],
    )
    .map_err(db)?
    .get(0))
}

/// Checks the minimum stock rules of an article in all ladders and keeps the open points "Minimum
/// stock below current" . Result: the created or updated points.
pub fn mindestlager_pruefen<C: GenericClient>(
    c: &mut C,
    nr: &str,
    z: &Zeit,
) -> Result<Vec<Gemeldet>, String> {
    let mut gemeldet = Vec::new();
    let staende = stand(c, nr)?;
    for s in staende {
        let Some(regel) = lagerregel_lesen(c, nr, &s.lager)? else {
            continue;
        };
        let bezug = lager_bezug(nr, &s.lager);
        let offen = offen_bestellt(c, nr, &s.lager)?;
        let frei = s.frei();
        let Some(prio) = mindestlager_lage(&regel, frei, offen) else {
            aufgabe::hinfaellig_falls_offen(
                c,
                Typ::Mindestlager,
                &bezug,
                if matches!(regel, Lagerregel::ExternGenuegt) {
                    "Lagerregel „extern genügt“"
                } else {
                    "Bestand wieder ausreichend oder schon bestellt"
                },
                z.jetzt,
                z.datum,
            )?;
            continue;
        };
        let Lagerregel::Mindestlager {
            mindest,
            ziel,
            verpackungseinheit,
        } = regel
        else {
            continue;
        };
        let menge = nachbestellmenge(ziel, frei, offen, verpackungseinheit);
        let quellen: Vec<Quelle> = katalog::quellen(c, nr)?
            .into_iter()
            .map(|(q, _)| q)
            .collect();
        let lieferant = quelle::waehlen(&quellen, z.jetzt, None).map(|q| q.lieferant.clone());
        let satz = match &lieferant {
            Some(l) => format!(
                "{nr} im Lager {}: frei {frei}, Mindestlager {mindest}. Vorschlag: {menge} Stück bei {l}",
                s.lager
            ),
            None => format!(
                "{nr} im Lager {}: frei {frei}, Mindestlager {mindest}. Vorschlag: {menge} Stück, derzeit kein Lieferant verfügbar",
                s.lager
            ),
        };
        let g = aufgabe::melden(
            c,
            &Meldung {
                typ: Typ::Mindestlager,
                bezug,
                satz,
                frist: None,
                prioritaet: prio,
                daten: json!({
                    "artikelnummer": nr,
                    "lager": s.lager,
                    "frei": frei,
                    "mindest": mindest,
                    "ziel": ziel,
                    "offen_bestellt": offen,
                    "menge": menge,
                    "lieferant": lieferant,
                }),
            },
            z.jetzt,
            z.datum,
        )?;
        gemeldet.push(g);
    }
    Ok(gemeldet)
}

/// Chapter 48 §3.3: The admin confirms the reorder proposal with one click or changes the quantity
/// or quantity. Supplier. Creates a supplier order (status "created", shipping follows with A-13)
/// and closes the point.
pub fn nachbestellung_bestaetigen<C: GenericClient>(
    c: &mut C,
    punkt: &str,
    menge: Option<i64>,
    lieferant: Option<&str>,
    a: &Admin,
    z: &Zeit,
) -> Result<Uuid, String> {
    let p = aufgabe::offene(c)?
        .into_iter()
        .find(|p| p.nummer == punkt)
        .ok_or_else(|| format!("offener Punkt {punkt} unbekannt oder abgeschlossen"))?;
    if p.typ != Typ::Mindestlager {
        return Err(format!("{punkt} ist kein Mindestlager-Punkt"));
    }
    let nr = p.daten["artikelnummer"]
        .as_str()
        .ok_or("Punkt ohne Artikel")?
        .to_string();
    let lager = p.daten["lager"]
        .as_str()
        .ok_or("Punkt ohne Lager")?
        .to_string();
    let menge = menge
        .or_else(|| p.daten["menge"].as_i64())
        .filter(|m| *m > 0)
        .ok_or("Menge fehlt oder ist nicht positiv")?;
    let lieferant = lieferant
        .map(str::to_string)
        .or_else(|| p.daten["lieferant"].as_str().map(str::to_string))
        .ok_or("kein Lieferant: bitte einen wählen")?;
    let gesperrt: bool = c
        .query_opt(
            "SELECT gesperrt FROM einkauf.lieferant WHERE id = $1",
            &[&lieferant],
        )
        .map_err(db)?
        .ok_or_else(|| format!("Lieferant {lieferant} unbekannt"))?
        .get(0);
    if gesperrt {
        return Err(format!("Lieferant {lieferant} ist gesperrt"));
    }
    sperren(c, &nr)?;
    let menge32 = i32::try_from(menge).map_err(|_| "Menge zu groß")?;
    let id = Uuid::new_v4();
    let inhalt = json!({
        "bestellung": id.to_string(), "artikelnummer": nr, "lager": lager,
        "lieferant": lieferant, "menge": menge, "punkt": punkt,
    });
    let admin_ev = admin_aktion(
        c,
        a,
        "lager.nachbestellen",
        "Nachbestellvorschlag (Kap. 48 §3.3)",
        &artikel_ref(&nr),
        p.it_ticket_id.clone(),
        inhalt.clone(),
        z,
    )?;
    let ev = buchen(
        c,
        "LIEFERANTENBESTELLUNG_ANGELEGT",
        &artikel_ref(&nr),
        &inhalt,
        &a.name,
        z,
        Some(admin_ev),
    )?;
    c.execute(
        "INSERT INTO einkauf.bestellung (id, lieferant_id, artikelnummer, lager_id, menge, offen,
             punkt, angelegt, event_id)
         VALUES ($1, $2, $3, $4, $5, $5, $6, $7, $8)",
        &[
            &id, &lieferant, &nr, &lager, &menge32, &punkt, &z.jetzt, &ev,
        ],
    )
    .map_err(db)?;
    aufgabe::abschliessen(
        c,
        punkt,
        &Abschluss::Erledigt {
            entscheidung: format!("nachbestellen {menge} bei {lieferant}"),
            admin: a.name.clone(),
            admin_event: Some(admin_ev),
        },
        z.jetzt,
        z.datum,
    )?;
    Ok(id)
}
