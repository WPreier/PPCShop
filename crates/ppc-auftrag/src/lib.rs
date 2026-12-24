//! `ppc-auftrag`: orders on invoice (ShopPlan chapters 42, 47 A-05 to A-08, 53 phase 1;
//! migrations 0023 and 0025).
//!
//! 1. [`kasse::kassenstand`] calculates what the customer sees, with a checksum.
//! 2. [`bestellen`] calculates again in the transaction of the order. Only if the checksum is the
//!    same, the order is created, own stock is reserved and the price is fixed (O-93).
//! 3. Company approval ([`firmenfreigabe`], K-18) and PPC approval ([`ppc_freigabe`], K-19) come
//!    one after the other. Without them, or with immediate acceptance, the order is accepted at
//!    once and the reservations become fixed.
//! 4. [`zurueckziehen`], [`stornieren`] and [`fristen_ablaufen`] end an order and release the stock.
//!
//! 5. [`versand_pruefen`] is the check before picking and handover.
//!
//! Every function runs in the transaction of the caller and books its events there (O-79).
//! Role: `ppc_core`. Locks are always taken in the order account, items, journal.

pub mod kasse;

use jiff::{SignedDuration, Timestamp};
use postgres::{GenericClient, Row};
use ppc_aufgabe::{self as aufgabe, Abschluss, Meldung, Prioritaet, Typ};
use ppc_katalog::db::{Admin, Zeit};
use ppc_katalog::nachweis;
use ppc_kunde::vorgabe;
use ppc_kunde::{self as kunde, Akteur, Konto, Rolle, admin_aktion, buchen, db};
use ppc_lager::db as lager;
use ppc_preis::Cent;
use serde_json::{Value, json};
use uuid::Uuid;

use kasse::{Anfrage, Besteller, Kassenstand, kassenstand};

/// A-07: the company has 14 days (O-91).
const FIRMENFREIGABE: SignedDuration = SignedDuration::from_hours(14 * 24);
/// After 10 of the 14 days PPC gets a hint (chapter 48 §2.4).
const FIRMENFREIGABE_REST: SignedDuration = SignedDuration::from_hours(4 * 24);
/// A-08: PPC has 2 working days, urgent after 1 (O-91). Only days on which PPC can be reached
/// count (A-AUF-06).
const PPC_FREIGABE_TAGE: u32 = 2;

/// Contract state of an order (chapter 42 §6). Payment, delivery and invoice have their own.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Status {
    WartetFirma,
    WartetPpc,
    Angenommen,
    /// Delivered and paid; set by the later modules.
    Abgeschlossen,
    Zurueckgezogen,
    /// Rejected or not approved in time.
    Erloschen,
    Storniert,
}

impl Status {
    const ALLE: [Status; 7] = [
        Self::WartetFirma,
        Self::WartetPpc,
        Self::Angenommen,
        Self::Abgeschlossen,
        Self::Zurueckgezogen,
        Self::Erloschen,
        Self::Storniert,
    ];

    pub fn als_text(self) -> &'static str {
        match self {
            Self::WartetFirma => "wartet_firma",
            Self::WartetPpc => "wartet_ppc",
            Self::Angenommen => "angenommen",
            Self::Abgeschlossen => "abgeschlossen",
            Self::Zurueckgezogen => "zurueckgezogen",
            Self::Erloschen => "erloschen",
            Self::Storniert => "storniert",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Bestellung {
    pub nummer: String,
    pub kundennummer: String,
    pub benutzer: Option<Uuid>,
    /// Name of the PPC admin who entered the order for the customer.
    pub erfasst_von: Option<String>,
    pub brutto: Cent,
    pub offen: Cent,
    pub status: Status,
    pub erlischt_am: Option<Timestamp>,
    event_id: Uuid,
}

/// Reference of an order in journal, reservations and open points.
pub fn bezug(nummer: &str) -> String {
    format!("BESTELLUNG:{nummer}")
}

const SPALTEN: &str = "nummer, kundennummer, benutzer_id, erfasst_von, brutto_cent, offen_cent, \
                       status, erlischt_am, event_id";

fn zeile(r: &Row) -> Result<Bestellung, String> {
    let s: String = r.get(6);
    Ok(Bestellung {
        nummer: r.get(0),
        kundennummer: r.get(1),
        benutzer: r.get(2),
        erfasst_von: r.get(3),
        brutto: Cent(r.get(4)),
        offen: Cent(r.get(5)),
        status: Status::ALLE
            .into_iter()
            .find(|x| x.als_text() == s)
            .ok_or_else(|| format!("unbekannter Wert {s}"))?,
        erlischt_am: r.get(7),
        event_id: r.get(8),
    })
}

pub fn lesen<C: GenericClient>(c: &mut C, nummer: &str) -> Result<Bestellung, String> {
    let r = c
        .query_opt(
            &format!("SELECT {SPALTEN} FROM auftrag.bestellung WHERE nummer = $1"),
            &[&nummer],
        )
        .map_err(db)?
        .ok_or_else(|| format!("Bestellung {nummer} unbekannt"))?;
    zeile(&r)
}

/// Locks account and items of an order and reads it again under the lock.
fn sperren<C: GenericClient>(c: &mut C, nummer: &str) -> Result<(Konto, Bestellung), String> {
    let nr = lesen(c, nummer)?.kundennummer;
    let konto = kunde::konto_sperren(c, &nr)?;
    artikel_sperren(c, &[nummer])?;
    Ok((konto, lesen(c, nummer)?))
}

fn artikel_sperren<C: GenericClient>(c: &mut C, nummern: &[&str]) -> Result<(), String> {
    for r in c
        .query(
            "SELECT DISTINCT artikelnummer FROM auftrag.position
              WHERE bestellung = ANY($1) ORDER BY artikelnummer",
            &[&nummern],
        )
        .map_err(db)?
    {
        lager::sperren(c, r.get(0))?;
    }
    Ok(())
}

// ------------------------------------------------------------ Order

#[derive(Debug, Clone)]
pub enum Ausgang {
    /// The order exists. `neu = false`: the button was pressed twice (G-01).
    Bestellt {
        nummer: String,
        status: Status,
        neu: bool,
    },
    /// Something changed or stands in the way: nothing was ordered, show the new state.
    Geaendert(Box<Kassenstand>),
    /// These confirmations are missing (K-20).
    BestaetigungFehlt(Vec<&'static str>),
}

/// Order button (chapter 47, 6.5).
///
/// `pruefsumme` is the checksum of the state the customer saw, `schluessel` a UUID per checkout.
/// `bestaetigungen` are the boxes the customer ticked, see [`Kassenstand::noetige_bestaetigungen`].
pub fn bestellen<C: GenericClient>(
    c: &mut C,
    a: &Anfrage<'_>,
    pruefsumme: &[u8; 32],
    schluessel: Uuid,
    bestaetigungen: &[&str],
    z: &Zeit,
) -> Result<Ausgang, String> {
    kunde::konto_sperren(c, &a.kundennummer)?;
    if let Some(r) = c
        .query_opt(
            "SELECT nummer, kundennummer, pruefsumme FROM auftrag.bestellung WHERE schluessel = $1",
            &[&schluessel],
        )
        .map_err(db)?
    {
        if r.get::<_, String>(1) != a.kundennummer || r.get::<_, Vec<u8>>(2) != pruefsumme {
            return Err("Dieser Warenkorb wurde schon anders bestellt".into());
        }
        let b = lesen(c, r.get(0))?;
        return Ok(Ausgang::Bestellt {
            nummer: b.nummer,
            status: b.status,
            neu: false,
        });
    }

    let ks = kassenstand(c, a, z)?;
    if !ks.bestellbar() || ks.pruefsumme != *pruefsumme {
        return Ok(Ausgang::Geaendert(Box::new(ks)));
    }
    let fehlt: Vec<_> = ks
        .noetige_bestaetigungen()
        .iter()
        .copied()
        .filter(|n| !bestaetigungen.contains(n))
        .collect();
    if !fehlt.is_empty() {
        return Ok(Ausgang::BestaetigungFehlt(fehlt));
    }

    let (status, erlischt) = if ks.umleitung("K-18") {
        (Status::WartetFirma, Some(z.jetzt + FIRMENFREIGABE))
    } else if ks.umleitung("K-19") {
        (Status::WartetPpc, Some(ppc_frist(c, z)?))
    } else {
        (Status::Angenommen, None)
    };
    let nummer = ppc_db::siegel::naechste_nummer(c, "BE", z.datum.year().into()).map_err(db)?;
    let bez = bezug(&nummer);
    let inhalt = json!({
        "bestellung": nummer,
        "kunde": a.kundennummer,
        "pruefsumme": ks.pruefsumme.iter().map(|b| format!("{b:02x}")).collect::<String>(),
        "positionen": ks.positionen.iter().map(|p| json!({
            "artikelnummer": p.artikelnummer, "menge": p.menge,
            "einzel_netto_cent": p.einzel_netto.0.to_string(), "ust_bp": p.ust.0,
            "artikel_revision": p.artikel_revision, "lieferant": p.lieferant,
            "nachweis": p.nachweis.map(|n| n.to_string()),
        })).collect::<Vec<_>>(),
        "netto_cent": ks.netto.0.to_string(),
        "steuer_cent": ks.steuer.0.to_string(),
        "brutto_cent": ks.brutto.0.to_string(),
        "zahlart": "rechnung",
    });
    let (benutzer, erfasst_von, actor, refs) = match a.besteller {
        Besteller::Benutzer(id) => (Some(id), None, id.to_string(), None),
        Besteller::Ppc(admin) => {
            let ev = admin_aktion(
                c,
                admin,
                2,
                "bestellung.erfassen",
                "Bestellung im Auftrag des Kunden",
                &bez,
                json!({"bestellung": nummer, "kunde": a.kundennummer}),
                z,
            )?;
            (None, Some(admin.name.clone()), admin.name.clone(), Some(ev))
        }
    };
    let ev = buchen(c, "BESTELLUNG_EINGEGANGEN", &bez, &inhalt, &actor, z, refs)?;
    let regel = &ks.konto.regel;
    let skonto = i32::try_from(regel.skonto.0).map_err(|_| "Skonto zu groß")?;
    let angenommen = (status == Status::Angenommen).then_some(z.jetzt);
    c.execute(
        "INSERT INTO auftrag.bestellung (nummer, kundennummer, kundenart, benutzer_id, erfasst_von,
             schluessel, kassenstand, pruefsumme, bestaetigungen, zahlart, zahlungsziel_tage,
             skonto_bp, skonto_tage, lieferland, netto_cent, steuer_cent, brutto_cent, offen_cent,
             status, erlischt_am, datum, eingegangen, angenommen, event_id)
         VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, 'rechnung', $10, $11, $12, $13, $14, $15, $16,
                 $16, $17, $18, $19, $20, $21, $22)",
        &[
            &nummer,
            &a.kundennummer,
            &ks.konto.art.als_text(),
            &benutzer,
            &erfasst_von,
            &schluessel,
            &ks.anzeige,
            &&ks.pruefsumme[..],
            &ks.noetige_bestaetigungen(),
            &regel.zahlungsziel_tage,
            &skonto,
            &regel.skonto_tage,
            &ks.lieferland,
            &ks.netto.0,
            &ks.steuer.0,
            &ks.brutto.0,
            &status.als_text(),
            &erlischt,
            &z.datum,
            &z.jetzt,
            &angenommen,
            &ev,
        ],
    )
    .map_err(db)?;
    c.execute(
        "INSERT INTO auftrag.angaben (bestellung, rechnungsadresse, lieferadresse, bestellreferenz,
             kostenstelle) VALUES ($1, $2, $3, $4, $5)",
        &[
            &nummer,
            &ks.rechnungsadresse,
            &ks.lieferadresse,
            &a.bestellreferenz,
            &a.kostenstelle,
        ],
    )
    .map_err(db)?;
    // Accepted at once: the reservation becomes fixed below, the hour is never used.
    let ablauf = erlischt.unwrap_or(z.jetzt + SignedDuration::from_hours(1));
    for (i, p) in ks.positionen.iter().enumerate() {
        let (eigen, rest) = if p.ware {
            let r = lager::reservieren(c, &p.artikelnummer, p.menge.into(), &bez, ablauf, z)?;
            (r.eigen, r.zu_beschaffen)
        } else {
            (0, 0)
        };
        c.execute(
            "INSERT INTO auftrag.position (bestellung, nr, artikelnummer, bezeichnung, menge,
                 preis_version, listen_netto_cent, einzel_netto_cent, netto_cent, ust_bp,
                 gestehung_e4, eigen, zu_beschaffen, artikel_revision, nachweis, lieferant)
             VALUES ($1, $2::int::smallint, $3, $4, $5::bigint::int, $6, $7, $8, $9, $10::bigint::int, $11,
                     $12::bigint::int, $13::bigint::int, $14, $15, $16)",
            &[
                &nummer,
                &i32::try_from(i + 1).map_err(|e| e.to_string())?,
                &p.artikelnummer,
                &p.bezeichnung,
                &i64::from(p.menge),
                &p.preis_version,
                &p.listen_netto.0,
                &p.einzel_netto.0,
                &p.netto.0,
                &p.ust.0,
                &p.gestehung.0,
                &eigen,
                &rest,
                &p.artikel_revision,
                &p.nachweis,
                &p.lieferant,
            ],
        )
        .map_err(db)?;
    }

    let b = lesen(c, &nummer)?;
    match status {
        Status::WartetFirma => {
            buchen(
                c,
                "FIRMENFREIGABE_ANGEFORDERT",
                &bez,
                &json!({"bestellung": nummer, "kunde": a.kundennummer,
                        "brutto_cent": ks.brutto.0.to_string()}),
                "ppc-core",
                z,
                Some(ev),
            )?;
        }
        Status::WartetPpc => ppc_freigabe_anfordern(c, &ks.konto, &b, z)?,
        _ => annehmen(c, &b, "ppc-core", z)?,
    }
    Ok(Ausgang::Bestellt {
        nummer,
        status,
        neu: true,
    })
}

fn ppc_frist<C: GenericClient>(c: &mut C, z: &Zeit) -> Result<Timestamp, String> {
    vorgabe::erreichbarkeit(c)?.spaeter(z.jetzt, PPC_FREIGABE_TAGE)
}

/// AUFTRAG_ANGENOMMEN (A-06): the contract is concluded, reservations become fixed.
fn annehmen<C: GenericClient>(
    c: &mut C,
    b: &Bestellung,
    actor: &str,
    z: &Zeit,
) -> Result<(), String> {
    c.execute(
        "UPDATE auftrag.bestellung SET status = 'angenommen', erlischt_am = NULL, angenommen = $2
          WHERE nummer = $1",
        &[&b.nummer, &z.jetzt],
    )
    .map_err(db)?;
    for (id, _) in lager::reservierungen_zu(c, &bezug(&b.nummer))? {
        lager::reservierung_fest(c, id, z)?;
    }
    buchen(
        c,
        "AUFTRAG_ANGENOMMEN",
        &bezug(&b.nummer),
        &json!({"bestellung": b.nummer, "kunde": b.kundennummer,
                "brutto_cent": b.brutto.0.to_string()}),
        actor,
        z,
        Some(b.event_id),
    )?;
    Ok(())
}

// ------------------------------------------------------------ Approvals

fn ppc_punkt(konto: &Konto, b: &Bestellung, prioritaet: Prioritaet) -> Meldung {
    Meldung {
        typ: Typ::BestellungFreigabe,
        bezug: bezug(&b.nummer),
        // The sentence goes into the ticket system: no names (chapter 39).
        satz: format!(
            "Bestellung {} über {} brutto wartet auf Freigabe (Bestellgrenze {})",
            b.nummer, b.brutto, konto.regel.bestellgrenze
        ),
        frist: b.erlischt_am,
        prioritaet,
        daten: json!({
            "kundennummer": b.kundennummer,
            "bestellung": b.nummer,
            "brutto_cent": b.brutto.0.to_string(),
            "bestellgrenze_cent": konto.regel.bestellgrenze.0.to_string(),
        }),
    }
}

fn ppc_freigabe_anfordern<C: GenericClient>(
    c: &mut C,
    konto: &Konto,
    b: &Bestellung,
    z: &Zeit,
) -> Result<(), String> {
    buchen(
        c,
        "BESTELLFREIGABE_ANGEFORDERT",
        &bezug(&b.nummer),
        &json!({"bestellung": b.nummer, "kunde": b.kundennummer,
                "brutto_cent": b.brutto.0.to_string(),
                "bestellgrenze_cent": konto.regel.bestellgrenze.0.to_string()}),
        "ppc-core",
        z,
        Some(b.event_id),
    )?;
    aufgabe::melden(
        c,
        &ppc_punkt(konto, b, Prioritaet::Normal),
        z.jetzt,
        z.datum,
    )?;
    Ok(())
}

/// The order waits for this approval, in time, and the customer may still buy on invoice.
fn entscheidbar(
    konto: &Konto,
    b: &Bestellung,
    status: Status,
    erteilt: bool,
    z: &Zeit,
) -> Result<(), String> {
    if b.status != status {
        return Err(format!(
            "Bestellung {} wartet nicht auf diese Freigabe",
            b.nummer
        ));
    }
    if b.erlischt_am.is_some_and(|t| t <= z.jetzt) {
        return Err(format!(
            "Die Frist für Bestellung {} ist abgelaufen",
            b.nummer
        ));
    }
    // A rejection is always possible. An approval is not, while the customer is locked (RF-18).
    if erteilt && konto.gesperrt.is_some() {
        return Err("Das Konto ist gesperrt, zuerst die Sperre klären".into());
    }
    if erteilt && !konto.regel.rechnungskauf {
        return Err("Rechnungskauf ist nicht freigegeben".into());
    }
    Ok(())
}

/// The evidence of every item is checked again: between order and approval up to 14 days pass, and
/// a new lock counts at once (chapter 51).
fn nachweise_pruefen<C: GenericClient>(c: &mut C, nummer: &str, z: &Zeit) -> Result<(), String> {
    for r in c
        .query(
            "SELECT p.artikelnummer, b.lieferland
               FROM auftrag.position p JOIN auftrag.bestellung b ON b.nummer = p.bestellung
               JOIN katalog.artikel a ON a.artikelnummer = p.artikelnummer
              WHERE p.bestellung = $1 AND a.art = 'ware' ORDER BY p.nr",
            &[&nummer],
        )
        .map_err(db)?
    {
        let nr: String = r.get(0);
        let s = nachweis::stand(c, &nr, r.get(1), z.jetzt)?;
        if s.lage.sperrt() {
            return Err(format!("{nr}: {}", s.lage.text()));
        }
    }
    Ok(())
}

/// Before picking and before handover: the order is accepted, PPC ships now, and every item still
/// has valid evidence. The shipping module (chapter 09) has to call it for both steps.
pub fn versand_pruefen<C: GenericClient>(c: &mut C, nummer: &str, z: &Zeit) -> Result<(), String> {
    if lesen(c, nummer)?.status != Status::Angenommen {
        return Err(format!("Bestellung {nummer} ist nicht angenommen"));
    }
    let naechste = vorgabe::erreichbarkeit(c)?.naechste_oeffnung(z.jetzt)?;
    if naechste != z.jetzt {
        return Err(format!(
            "Versand erst wieder ab {}",
            vorgabe::ortszeit(naechste)?
        ));
    }
    nachweise_pruefen(c, nummer, z)
}

#[allow(clippy::too_many_arguments)]
fn freigabe_ablegen<C: GenericClient>(
    c: &mut C,
    b: &Bestellung,
    art: &str,
    erteilt: bool,
    wer_art: &str,
    wer: &str,
    refs: Option<Uuid>,
    z: &Zeit,
) -> Result<(), String> {
    let typ = match (art, erteilt) {
        ("firma", true) => "FIRMENFREIGABE_ERTEILT",
        ("firma", false) => "FIRMENFREIGABE_ABGELEHNT",
        (_, true) => "BESTELLFREIGABE_ERTEILT",
        (_, false) => "BESTELLFREIGABE_ABGELEHNT",
    };
    let ev = buchen(
        c,
        typ,
        &bezug(&b.nummer),
        &json!({"bestellung": b.nummer, "kunde": b.kundennummer, "wer_art": wer_art, "wer": wer}),
        wer,
        z,
        refs.or(Some(b.event_id)),
    )?;
    c.execute(
        "INSERT INTO auftrag.freigabe (bestellung, art, erteilt, wer_art, wer, zeitpunkt, event_id)
         VALUES ($1, $2, $3, $4, $5, $6, $7)",
        &[&b.nummer, &art, &erteilt, &wer_art, &wer, &z.jetzt, &ev],
    )
    .map_err(db)?;
    Ok(())
}

/// Decision of the company (A-07, SV-05). The first one counts. Decision makers, customer admins
/// and PPC are on equal terms; nobody approves his own order unless he is the only one who could.
///
/// `grund` is required when PPC decides. The reason of a customer belongs into the mail to the
/// person who ordered, not into the journal.
pub fn firmenfreigabe<C: GenericClient>(
    c: &mut C,
    nummer: &str,
    wer: &Akteur<'_>,
    erteilt: bool,
    grund: &str,
    z: &Zeit,
) -> Result<Status, String> {
    let (konto, b) = sperren(c, nummer)?;
    entscheidbar(&konto, &b, Status::WartetFirma, erteilt, z)?;
    if erteilt {
        nachweise_pruefen(c, nummer, z)?;
    }
    let (wer_art, name, refs) = match wer {
        Akteur::Benutzer(id) => {
            let alle = kunde::benutzer(c, &b.kundennummer)?;
            let ich = alle
                .iter()
                .find(|x| x.id == *id && x.darf_freigeben())
                .ok_or("keine Berechtigung")?;
            if b.benutzer == Some(*id) && alle.iter().any(|x| x.id != *id && x.darf_freigeben()) {
                return Err("Die eigene Bestellung gibt jemand anderer frei".into());
            }
            let art = if ich.freigaberecht {
                "entscheider"
            } else {
                "kunden_admin"
            };
            (art, id.to_string(), None)
        }
        Akteur::Ppc(a) => {
            if b.erfasst_von.as_ref() == Some(&a.name) {
                return Err("Die selbst erfasste Bestellung gibt jemand anderer frei".into());
            }
            let ev = admin_aktion(
                c,
                a,
                2,
                "bestellung.firmenfreigabe",
                grund,
                &bezug(nummer),
                json!({"bestellung": nummer, "erteilt": erteilt}),
                z,
            )?;
            ("ppc_admin", a.name.clone(), Some(ev))
        }
    };
    freigabe_ablegen(c, &b, "firma", erteilt, wer_art, &name, refs, z)?;
    aufgabe::hinfaellig_falls_offen(
        c,
        Typ::FirmenfreigabeUeberfaellig,
        &bezug(nummer),
        "Firma hat entschieden",
        z.jetzt,
        z.datum,
    )?;
    if !erteilt {
        beenden(c, &b, Ende::Erloschen("firma_abgelehnt"), &name, refs, z)?;
        return Ok(Status::Erloschen);
    }
    // RF-11: only now does the PPC limit count. The order itself is already in the sum.
    if kasse::ueber_grenze(c, &konto, Cent(0))? {
        let frist = ppc_frist(c, z)?;
        c.execute(
            "UPDATE auftrag.bestellung SET status = 'wartet_ppc', erlischt_am = $2 WHERE nummer = $1",
            &[&nummer, &frist],
        )
        .map_err(db)?;
        lager::reservierungen_verlaengern(c, &bezug(nummer), frist, z)?;
        let b = lesen(c, nummer)?;
        ppc_freigabe_anfordern(c, &konto, &b, z)?;
        return Ok(Status::WartetPpc);
    }
    annehmen(c, &b, "ppc-core", z)?;
    Ok(Status::Angenommen)
}

/// Decision of PPC about an order above the limit (A-08, admin level 2, ZAH-14, ZAH-15).
pub fn ppc_freigabe<C: GenericClient>(
    c: &mut C,
    nummer: &str,
    admin: &Admin,
    erteilt: bool,
    grund: &str,
    z: &Zeit,
) -> Result<Status, String> {
    let (konto, b) = sperren(c, nummer)?;
    entscheidbar(&konto, &b, Status::WartetPpc, erteilt, z)?;
    if erteilt {
        nachweise_pruefen(c, nummer, z)?;
    }
    let punkt = aufgabe::offener(c, Typ::BestellungFreigabe, &bezug(nummer))?;
    let admin = Admin {
        it_ticket_id: admin
            .it_ticket_id
            .clone()
            .or_else(|| punkt.as_ref().and_then(|p| p.it_ticket_id.clone())),
        ..admin.clone()
    };
    let ev = admin_aktion(
        c,
        &admin,
        2,
        "bestellung.freigabe",
        grund,
        &bezug(nummer),
        json!({"bestellung": nummer, "erteilt": erteilt}),
        z,
    )?;
    freigabe_ablegen(c, &b, "ppc", erteilt, "ppc_admin", &admin.name, Some(ev), z)?;
    if let Some(p) = punkt {
        aufgabe::abschliessen(
            c,
            &p.nummer,
            &Abschluss::Erledigt {
                entscheidung: if erteilt { "freigeben" } else { "ablehnen" }.into(),
                admin: admin.name.clone(),
                admin_event: Some(ev),
            },
            z.jetzt,
            z.datum,
        )?;
    }
    if erteilt {
        annehmen(c, &b, &admin.name, z)?;
        Ok(Status::Angenommen)
    } else {
        beenden(
            c,
            &b,
            Ende::Erloschen("ppc_abgelehnt"),
            &admin.name,
            Some(ev),
            z,
        )?;
        Ok(Status::Erloschen)
    }
}

// ------------------------------------------------------------ End of an order

#[derive(Clone, Copy)]
enum Ende {
    Zurueckgezogen,
    Erloschen(&'static str),
    Storniert,
}

/// Ends an order, releases its stock and closes its open points.
fn beenden<C: GenericClient>(
    c: &mut C,
    b: &Bestellung,
    ende: Ende,
    actor: &str,
    refs: Option<Uuid>,
    z: &Zeit,
) -> Result<(), String> {
    let (status, typ, grund) = match ende {
        Ende::Zurueckgezogen => (Status::Zurueckgezogen, "BESTELLUNG_ZURUECKGEZOGEN", None),
        Ende::Erloschen(g) => (Status::Erloschen, "BESTELLUNG_ERLOSCHEN", Some(g)),
        Ende::Storniert => (Status::Storniert, "BESTELLUNG_STORNIERT", None),
    };
    let bez = bezug(&b.nummer);
    c.execute(
        "UPDATE auftrag.bestellung SET status = $2, erlischt_am = NULL, beendet = $3, offen_cent = 0
          WHERE nummer = $1",
        &[&b.nummer, &status.als_text(), &z.jetzt],
    )
    .map_err(db)?;
    let mut inhalt = json!({"bestellung": b.nummer, "kunde": b.kundennummer,
                            "brutto_cent": b.brutto.0.to_string()});
    if let Some(g) = grund {
        inhalt["grund"] = Value::from(g);
    }
    buchen(c, typ, &bez, &inhalt, actor, z, refs.or(Some(b.event_id)))?;
    for (id, _) in lager::reservierungen_zu(c, &bez)? {
        lager::reservierung_freigeben(c, id, "Bestellung beendet", "ppc-core", z)?;
    }
    for t in [Typ::BestellungFreigabe, Typ::FirmenfreigabeUeberfaellig] {
        aufgabe::hinfaellig_falls_offen(c, t, &bez, "Bestellung beendet", z.jetzt, z.datum)?;
    }
    Ok(())
}

/// The customer withdraws an order that is not accepted yet (A-06 "AB vor Annahme").
pub fn zurueckziehen<C: GenericClient>(
    c: &mut C,
    nummer: &str,
    benutzer: Uuid,
    z: &Zeit,
) -> Result<(), String> {
    let (_, b) = sperren(c, nummer)?;
    let darf = kunde::benutzer(c, &b.kundennummer)?.iter().any(|x| {
        x.id == benutzer
            && x.aktiv
            && (b.benutzer == Some(benutzer) || matches!(x.rolle, Rolle::Inhaber | Rolle::Admin))
    });
    if !darf {
        return Err("keine Berechtigung".into());
    }
    if !matches!(b.status, Status::WartetFirma | Status::WartetPpc) {
        return Err("Nur eine noch nicht angenommene Bestellung lässt sich zurückziehen".into());
    }
    beenden(c, &b, Ende::Zurueckgezogen, &benutzer.to_string(), None, z)
}

/// PPC cancels an accepted order before invoice and payment (admin level 3). Afterwards it takes a
/// credit note or a refund (A-18 to A-20).
pub fn stornieren<C: GenericClient>(
    c: &mut C,
    nummer: &str,
    admin: &Admin,
    grund: &str,
    z: &Zeit,
) -> Result<(), String> {
    let (_, b) = sperren(c, nummer)?;
    if b.status != Status::Angenommen {
        return Err(format!("Bestellung {nummer} ist nicht angenommen"));
    }
    let verrechnet: bool = c
        .query_one(
            "SELECT EXISTS (SELECT 1 FROM beleg.beleg
                             WHERE art = 'rechnung' AND bezug @> ARRAY[$1::text])",
            &[&nummer],
        )
        .map_err(db)?
        .get(0);
    if verrechnet || b.offen != b.brutto {
        return Err("Schon verrechnet oder bezahlt: Gutschrift oder Erstattung nötig".into());
    }
    let ev = admin_aktion(
        c,
        admin,
        3,
        "bestellung.storno",
        grund,
        &bezug(nummer),
        json!({"bestellung": nummer}),
        z,
    )?;
    beenden(c, &b, Ende::Storniert, &admin.name, Some(ev), z)
}

/// Timetable (every minute): orders whose approval is overdue expire (O-91); shortly before, the
/// open points become urgent or appear. Result: the expired order numbers.
pub fn fristen_ablaufen<C: GenericClient>(c: &mut C, z: &Zeit) -> Result<Vec<String>, String> {
    let zeilen = c
        .query(
            "SELECT nummer, kundennummer FROM auftrag.bestellung WHERE erlischt_am <= $1
              ORDER BY kundennummer, nummer",
            &[&(z.jetzt + FIRMENFREIGABE_REST)],
        )
        .map_err(db)?;
    let mut konten = std::collections::BTreeMap::new();
    for r in &zeilen {
        let nr: String = r.get(1);
        let k = kunde::konto_sperren(c, &nr)?;
        konten.insert(nr, k);
    }
    let nummern: Vec<&str> = zeilen.iter().map(|r| r.get(0)).collect();
    artikel_sperren(c, &nummern)?;
    let morgen = vorgabe::erreichbarkeit(c)?.spaeter(z.jetzt, 1)?;
    let mut erloschen = Vec::new();
    for nummer in nummern {
        // Read again: a decision may have come in while waiting for the lock.
        let b = lesen(c, nummer)?;
        let Some(frist) = b.erlischt_am else { continue };
        let firma = b.status == Status::WartetFirma;
        if frist <= z.jetzt {
            let grund = if firma { "frist_firma" } else { "frist_ppc" };
            beenden(c, &b, Ende::Erloschen(grund), "ppc-core", None, z)?;
            erloschen.push(b.nummer);
        } else if firma {
            // Only a hint, so it appears once and not again after "nichts tun".
            let schon: bool = c
                .query_one(
                    "SELECT EXISTS (SELECT 1 FROM aufgabe.punkt WHERE typ = $1 AND bezug = $2)",
                    &[
                        &Typ::FirmenfreigabeUeberfaellig.als_text(),
                        &bezug(&b.nummer),
                    ],
                )
                .map_err(db)?
                .get(0);
            if !schon {
                aufgabe::melden(
                    c,
                    &Meldung {
                        typ: Typ::FirmenfreigabeUeberfaellig,
                        bezug: bezug(&b.nummer),
                        satz: format!(
                            "Bestellung {} wartet seit 10 Tagen auf die Freigabe der Firma",
                            b.nummer
                        ),
                        frist: b.erlischt_am,
                        prioritaet: Prioritaet::Normal,
                        daten: json!({"kundennummer": b.kundennummer, "bestellung": b.nummer}),
                    },
                    z.jetzt,
                    z.datum,
                )?;
            }
        } else if frist <= morgen
            && let Some(k) = konten.get(&b.kundennummer)
            && aufgabe::offener(c, Typ::BestellungFreigabe, &bezug(&b.nummer))?
                .is_none_or(|p| p.prioritaet == Prioritaet::Normal)
        {
            aufgabe::melden(c, &ppc_punkt(k, &b, Prioritaet::Dringend), z.jetzt, z.datum)?;
        }
    }
    Ok(erloschen)
}
