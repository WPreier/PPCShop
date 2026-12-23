//! Checkout state and check chain (ShopPlan chapter 47, A-05, sections 6.1 and 6.2).
//!
//! The checkout state contains everything the customer sees: items, prices, tax, terms, addresses.
//! Its checksum comes back with the order button. If the new calculation gives another checksum,
//! no order is created.
//!
//! Checks that belong to later modules are not here yet: offers (K-04), promotion codes and
//! vouchers (K-09, K-10), delivery type, area, costs and time slots (K-12 to K-15), other
//! countries (K-16). See docs/kunden-auftraege.md.
//!
//! If a price had to be raised to the minimum surcharge, the checkout opens an open point
//! (A-AUF-04): the agreement with the customer cannot be kept, and an admin has to know.

use postgres::GenericClient;
use ppc_aufgabe::{self as aufgabe, Meldung, Prioritaet, Typ};
use ppc_journal::kanon;
use ppc_katalog::db::{self as katalog, Admin, Zeit};
use ppc_katalog::nachweis;
use ppc_kunde::vorgabe::{self, Bestellgrenzen, Zahlart};
use ppc_kunde::{self as kunde, Benutzer, Konto, Kundenart, db};
use ppc_lager::{Verfuegbarkeit, db as lager};
use ppc_preis::kondition::{self, Bedingungen, Staffel};
use ppc_preis::{Betrag, Bp, Cent};
use serde_json::{Value, json};
use uuid::Uuid;

/// Highest quantity per item in one order (K-05). Larger quantities go through an offer.
pub const MENGE_HOECHSTENS: u32 = 9_999;
/// Highest number of items in one order.
pub const POSITIONEN_HOECHSTENS: usize = 200;

/// Who places the order.
#[derive(Debug, Clone)]
pub enum Besteller<'a> {
    /// A signed-in user of the customer.
    Benutzer(Uuid),
    /// PPC on behalf of a customer without web access (chapter 53, phase 1). Admin level 2.
    Ppc(&'a Admin),
}

/// Content of the shopping cart and the choices in the checkout.
#[derive(Debug, Clone)]
pub struct Anfrage<'a> {
    pub kundennummer: String,
    pub besteller: Besteller<'a>,
    /// Item number and quantity.
    pub positionen: Vec<(String, u32)>,
    pub rechnungsadresse: Uuid,
    pub lieferadresse: Uuid,
    /// The customer's own order number, printed on the invoice.
    pub bestellreferenz: String,
    pub kostenstelle: String,
}

/// Result of a check (chapter 47, 6.2). "In order" is not reported.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Art {
    /// Not possible like this.
    Hindernis,
    /// Possible, but needs approval afterwards.
    Umleitung,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Befund {
    /// Number of the check, e.g. `K-19`.
    pub pruefung: &'static str,
    pub art: Art,
    pub text: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Position {
    pub artikelnummer: String,
    pub bezeichnung: String,
    pub menge: u32,
    pub preis_version: i64,
    pub listen_netto: Cent,
    /// Net price per unit after all discounts.
    pub einzel_netto: Cent,
    pub netto: Cent,
    pub ust: Bp,
    pub(crate) gestehung: Betrag,
    pub ware: bool,
    /// Text for the customer, e.g. "Auf Lager" or "Lieferbar in 2 bis 4 Tagen".
    pub lieferung: String,
    /// Revision of the article the customer saw (migration 0025).
    pub artikel_revision: i32,
    /// Evidence that released the article for the country; services have none.
    pub nachweis: Option<i64>,
    /// Supplier of what does not come from own stock.
    pub lieferant: Option<String>,
    /// Weight and volume of the whole quantity; `None` = not entered yet.
    pub versand: Option<Versand>,
    pub(crate) anhebung: Option<Anhebung>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Versand {
    pub gewicht_g: i64,
    pub volumen_mm3: i64,
}

/// The price of the customer was below the minimum surcharge.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Anhebung {
    /// Net per unit according to the conditions.
    vereinbart: Cent,
    mindest: Cent,
    festpreis: bool,
}

#[derive(Debug, Clone)]
pub struct Kassenstand {
    pub positionen: Vec<Position>,
    pub netto: Cent,
    pub steuer: Cent,
    pub brutto: Cent,
    pub befunde: Vec<Befund>,
    /// SHA-256 over [`Kassenstand::anzeige`]; the order button sends it back.
    pub pruefsumme: [u8; 32],
    /// Everything the customer sees, without names and addresses.
    pub anzeige: Value,
    pub(crate) konto: Konto,
    pub(crate) rechnungsadresse: Value,
    pub(crate) lieferadresse: Value,
    pub(crate) lieferland: String,
}

impl Kassenstand {
    pub fn bestellbar(&self) -> bool {
        !self.befunde.iter().any(|b| b.art == Art::Hindernis)
    }

    pub(crate) fn umleitung(&self, pruefung: &str) -> bool {
        self.befunde
            .iter()
            .any(|b| b.art == Art::Umleitung && b.pruefung == pruefung)
    }

    /// Confirmations the customer has to give before ordering (K-20).
    pub fn noetige_bestaetigungen(&self) -> &'static [&'static str] {
        match (self.konto.art, self.konto.regel.sofortannahme) {
            (Kundenart::Privat, true) => &["agb", "ruecktritt", "ara", "e_zustellung"],
            (Kundenart::Privat, false) => &["agb", "ruecktritt"],
            (Kundenart::Firma, true) => &["agb", "ara", "e_zustellung"],
            (Kundenart::Firma, false) => &["agb"],
        }
    }
}

/// Runs the check chain. Locks the account and then all items in sorted order.
pub fn kassenstand<C: GenericClient>(
    c: &mut C,
    a: &Anfrage<'_>,
    z: &Zeit,
) -> Result<Kassenstand, String> {
    let konto = kunde::konto_sperren(c, &a.kundennummer)?;
    let mut befunde = Vec::new();
    let mut hindernis = |pruefung, text: String| {
        befunde.push(Befund {
            pruefung,
            art: Art::Hindernis,
            text,
        });
    };

    // K-01 account. A user of another customer is the same as an unknown one (KON-06).
    let benutzer: Option<Benutzer> = match a.besteller {
        Besteller::Benutzer(id) => Some(
            kunde::benutzer(c, &a.kundennummer)?
                .into_iter()
                .find(|b| b.id == id && b.aktiv)
                .ok_or("Benutzer unbekannt")?,
        ),
        Besteller::Ppc(_) => None,
    };
    if !konto.bestaetigt {
        hindernis("K-01", "Das Konto ist noch nicht bestätigt".into());
    }
    if konto.gesperrt.is_some() {
        hindernis(
            "K-01",
            "Das Konto ist für Bestellungen gesperrt, bitte PPC kontaktieren".into(),
        );
    }
    if benutzer.as_ref().is_some_and(|b| !b.rolle.darf_bestellen()) {
        hindernis("K-01", "Diese Rolle darf nicht bestellen".into());
    }

    // K-13: addresses. The country decides which evidence an item needs.
    let rechnung = kunde::adresse(c, &a.kundennummer, a.rechnungsadresse)?;
    let lieferung = kunde::adresse(c, &a.kundennummer, a.lieferadresse)?;
    if rechnung.art != kunde::Adressart::Rechnung {
        return Err("Das ist keine Rechnungsadresse".into());
    }

    // K-02 to K-07 per item.
    if a.positionen.is_empty() {
        return Err("Der Warenkorb ist leer".into());
    }
    if a.positionen.len() > POSITIONEN_HOECHSTENS {
        return Err(format!(
            "Höchstens {POSITIONEN_HOECHSTENS} Positionen je Bestellung"
        ));
    }
    let mut sortiert = a.positionen.clone();
    sortiert.sort();
    if sortiert.windows(2).any(|w| w[0].0 == w[1].0) {
        return Err("Ein Artikel steht zweimal im Warenkorb".into());
    }
    let mut positionen = Vec::new();
    for (nr, menge) in &sortiert {
        if !(1..=MENGE_HOECHSTENS).contains(menge) {
            hindernis(
                "K-05",
                format!("{nr}: Menge muss zwischen 1 und {MENGE_HOECHSTENS} liegen"),
            );
            continue;
        }
        match position(c, &konto.kundennummer, nr, *menge, &lieferung.land, z)? {
            Ok(p) => {
                anhebung_melden(c, &konto.kundennummer, &p, z)?;
                if p.ware && p.versand.is_none() {
                    hindernis("K-05", format!("{nr}: Gewicht und Maße fehlen noch"));
                }
                positionen.push(p);
            }
            Err((pruefung, text)) => hindernis(pruefung, format!("{nr}: {text}")),
        }
    }

    // K-16: only delivery within Austria until the other countries are approved.
    if lieferung.land != "AT" {
        hindernis("K-16", "Lieferung derzeit nur innerhalb Österreichs".into());
    }

    // K-17: phase 1 knows only invoice purchase.
    if !konto.regel.rechnungskauf {
        hindernis("K-17", "Rechnungskauf ist nicht freigegeben".into());
    }

    let (netto, steuer) = summen(&positionen);
    let brutto = Cent(netto.0 + steuer.0);

    // K-05, K-17: highest limits per order. Anything above has to be agreed with PPC.
    let grenzen = vorgabe::grenzen_fuer(
        c,
        &konto.kundennummer,
        konto.art,
        Zahlart::Rechnung,
        z.datum,
    )?;
    befunde.extend(ueber_hoechstgrenze(&grenzen, brutto, &positionen));

    // K-18: budgets of the company, counted per calendar month over all orders not cancelled.
    if konto.art == Kundenart::Firma {
        let (firma, person): (i64, i64) = {
            let id = benutzer.as_ref().map(|b| b.id);
            let r = c
                .query_one(
                    "SELECT coalesce(sum(brutto_cent), 0)::bigint,
                            coalesce(sum(brutto_cent) FILTER (WHERE benutzer_id = $3), 0)::bigint
                       FROM auftrag.bestellung
                      WHERE kundennummer = $1 AND datum BETWEEN $2 AND $4
                        AND status IN ('wartet_firma', 'wartet_ppc', 'angenommen', 'abgeschlossen')",
                    &[
                        &a.kundennummer,
                        &z.datum.first_of_month(),
                        &id,
                        &z.datum.last_of_month(),
                    ],
                )
                .map_err(db)?;
            (r.get(0), r.get(1))
        };
        let ueber = |budget: Option<Cent>, bisher: i64| {
            budget.is_some_and(|b| b.0 == 0 || bisher + brutto.0 > b.0)
        };
        if ueber(benutzer.as_ref().and_then(|b| b.budget_monat), person)
            || ueber(konto.budget_monat, firma)
        {
            befunde.push(Befund {
                pruefung: "K-18",
                art: Art::Umleitung,
                text: "Das Monatsbudget reicht nicht: Freigabe der Firma nötig".into(),
            });
        }
    }

    // K-19: cumulative order limit.
    if ueber_grenze(c, &konto, brutto)? {
        befunde.push(Befund {
            pruefung: "K-19",
            art: Art::Umleitung,
            text: format!(
                "Über der Bestellgrenze von {}: Freigabe durch PPC nötig",
                konto.regel.bestellgrenze
            ),
        });
    }

    let rechnungsadresse = rechnung.als_json();
    let lieferadresse = lieferung.als_json();
    let anzeige = json!({
        "kunde": konto.kundennummer,
        "kundenart": konto.art.als_text(),
        "waehrung": "EUR",
        "positionen": positionen.iter().map(|p| json!({
            "artikelnummer": p.artikelnummer,
            "bezeichnung": p.bezeichnung,
            "menge": p.menge,
            "preis_version": p.preis_version,
            "listen_netto_cent": p.listen_netto.0.to_string(),
            "einzel_netto_cent": p.einzel_netto.0.to_string(),
            "netto_cent": p.netto.0.to_string(),
            "ust_bp": p.ust.0,
            "lieferung": p.lieferung,
            "artikel_revision": p.artikel_revision,
        })).collect::<Vec<_>>(),
        "netto_cent": netto.0.to_string(),
        "steuer_cent": steuer.0.to_string(),
        "brutto_cent": brutto.0.to_string(),
        "zahlart": "rechnung",
        "zahlungsziel_tage": konto.regel.zahlungsziel_tage,
        "skonto_bp": konto.regel.skonto.0,
        "skonto_tage": konto.regel.skonto_tage,
        "lieferland": lieferung.land,
        // Addresses only as ids: the order must stay free of personal data (chapter 39).
        "rechnungsadresse": a.rechnungsadresse.to_string(),
        "lieferadresse": a.lieferadresse.to_string(),
        "umleitungen": befunde.iter().filter(|b| b.art == Art::Umleitung)
            .map(|b| b.pruefung).collect::<Vec<_>>(),
    });
    let pruefsumme = sha256(&kanon::kanonisch(&anzeige).map_err(|e| e.to_string())?);
    Ok(Kassenstand {
        positionen,
        netto,
        steuer,
        brutto,
        befunde,
        pruefsumme,
        anzeige,
        konto,
        rechnungsadresse,
        lieferadresse,
        lieferland: lieferung.land,
    })
}

pub(crate) fn sha256(b: &[u8]) -> [u8; 32] {
    use sha2::Digest;
    sha2::Sha256::digest(b).into()
}

/// K-19: open orders + open claims + new amount against the order limit. Does not apply with
/// immediate acceptance (O-92). `offen_cent` covers both parts: it starts with the full amount and
/// goes down with each payment.
pub(crate) fn ueber_grenze<C: GenericClient>(
    c: &mut C,
    konto: &Konto,
    neu: Cent,
) -> Result<bool, String> {
    if konto.regel.sofortannahme {
        return Ok(false);
    }
    let offen: i64 = c
        .query_one(
            "SELECT coalesce(sum(offen_cent), 0)::bigint FROM auftrag.bestellung
              WHERE kundennummer = $1 AND status IN ('wartet_firma', 'wartet_ppc', 'angenommen')",
            &[&konto.kundennummer],
        )
        .map_err(db)?
        .get(0);
    Ok(offen + neu.0 > konto.regel.bestellgrenze.0)
}

/// Net total and tax. The tax is calculated per rate on the sum of the items, exactly like the
/// invoice (`ppc-docgen`), so that order and invoice never differ by a cent.
fn summen(p: &[Position]) -> (Cent, Cent) {
    let mut je_satz = std::collections::BTreeMap::<i64, i64>::new();
    for x in p {
        *je_satz.entry(x.ust.0).or_default() += x.netto.0;
    }
    let netto = je_satz.values().sum();
    let steuer = je_satz
        .iter()
        .map(|(satz, n)| Cent(*n).plus_prozent(Bp(*satz)).0 - n)
        .sum();
    (Cent(netto), Cent(steuer))
}

/// `500000`, 3 → `500`; `500`, 3 → `0,5`.
fn dezimal(wert: i64, stellen: usize) -> String {
    let t = format!("{wert:0>b$}", b = stellen + 1);
    let (ganz, rest) = t.split_at(t.len() - stellen);
    match rest.trim_end_matches('0') {
        "" => ganz.into(),
        rest => format!("{ganz},{rest}"),
    }
}

fn ueber_hoechstgrenze(g: &Bestellgrenzen, brutto: Cent, positionen: &[Position]) -> Vec<Befund> {
    let summe = |f: fn(&Versand) -> i64| -> i64 {
        positionen
            .iter()
            .filter_map(|p| p.versand.as_ref())
            .map(f)
            .fold(0, i64::saturating_add)
    };
    let mut b = Vec::new();
    let mut melden = |pruefung, grenze: String| {
        b.push(Befund {
            pruefung,
            art: Art::Hindernis,
            text: format!(
                "Über der Höchstgrenze von {grenze} je Bestellung: bitte mit PPC vereinbaren"
            ),
        });
    };
    if brutto > g.betrag {
        melden("K-17", format!("{} auf Rechnung", g.betrag));
    }
    if summe(|v| v.volumen_mm3) > g.volumen_cm3.saturating_mul(1000) {
        melden("K-05", format!("{} m³", dezimal(g.volumen_cm3, 6)));
    }
    if summe(|v| v.gewicht_g) > g.gewicht_g {
        melden("K-05", format!("{} kg", dezimal(g.gewicht_g, 3)));
    }
    b
}

/// A-AUF-04: open point (and with it a ticket) as soon as a price is raised to the minimum
/// surcharge. One per customer and article. What an admin decided to leave does not come back until
/// the prices change.
fn anhebung_melden<C: GenericClient>(
    c: &mut C,
    kundennummer: &str,
    p: &Position,
    z: &Zeit,
) -> Result<(), String> {
    let typ = Typ::Mindestaufschlag;
    let bezug = format!("{}:ARTIKEL:{}", kunde::bezug(kundennummer), p.artikelnummer);
    let offen = aufgabe::offener(c, typ, &bezug)?;
    let Some(a) = p.anhebung else {
        // A smaller quantity can have a higher price, that settles nothing.
        let menge = |p: &aufgabe::Punkt| p.daten["menge"].as_u64().unwrap_or(0);
        if offen.is_some_and(|o| u64::from(p.menge) >= menge(&o)) {
            aufgabe::hinfaellig_falls_offen(
                c,
                typ,
                &bezug,
                "Preis liegt wieder über dem Mindestaufschlag",
                z.jetzt,
                z.datum,
            )?;
        }
        return Ok(());
    };
    let gleich = json!({
        "vereinbart_cent": a.vereinbart.0.to_string(),
        "mindest_cent": a.mindest.0.to_string(),
    });
    if offen.is_some_and(|o| {
        o.daten["vereinbart_cent"] == gleich["vereinbart_cent"]
            && o.daten["mindest_cent"] == gleich["mindest_cent"]
    }) || aufgabe::schon_entschieden(c, typ, &bezug, &gleich)?
    {
        return Ok(());
    }
    aufgabe::melden(
        c,
        &Meldung {
            typ,
            bezug,
            satz: format!(
                "{}: Kundenpreis {} netto liegt unter dem Mindestaufschlag, verrechnet werden {}",
                p.artikelnummer, a.vereinbart, p.einzel_netto
            ),
            frist: None,
            prioritaet: Prioritaet::Normal,
            daten: json!({
                "kundennummer": kundennummer,
                "artikelnummer": p.artikelnummer,
                "menge": p.menge,
                "festpreis": a.festpreis,
                "vereinbart_cent": gleich["vereinbart_cent"],
                "mindest_cent": gleich["mindest_cent"],
            }),
        },
        z.jetzt,
        z.datum,
    )?;
    Ok(())
}

type Hindernis = (&'static str, String);

fn position<C: GenericClient>(
    c: &mut C,
    kundennummer: &str,
    nr: &str,
    menge: u32,
    land: &str,
    z: &Zeit,
) -> Result<Result<Position, Hindernis>, String> {
    // Price first, then inventory; both stay as they are until the end of the transaction.
    let preis = c
        .query_opt(
            "SELECT version, netto_cent, ust_bp, gestehung_e4, bestellbar, sperrgrund
               FROM preis.aktuell WHERE artikelnummer = $1 FOR SHARE",
            &[&nr],
        )
        .map_err(db)?;
    lager::sperren(c, nr)?;
    let artikel = c
        .query_opt(
            "SELECT a.name, a.art, a.status, a.gruppe_id,
                    coalesce(a.mindestaufschlag_bp, g.mindestaufschlag_bp),
                    a.gewicht_g::bigint, a.laenge_mm::bigint * a.breite_mm * a.hoehe_mm,
                    (SELECT max(revision) FROM katalog.artikel_revision r
                      WHERE r.artikelnummer = a.artikelnummer)
               FROM katalog.artikel a JOIN katalog.artikelgruppe g ON g.id = a.gruppe_id
              WHERE a.artikelnummer = $1 FOR SHARE OF a",
            &[&nr],
        )
        .map_err(db)?;
    let (Some(preis), Some(artikel)) = (preis, artikel) else {
        return Ok(Err(("K-02", "nicht im Verkauf".into())));
    };
    let art: String = artikel.get(1);
    if artikel.get::<_, String>(2) != "aktiv" {
        return Ok(Err(("K-02", "nicht im Verkauf".into())));
    }
    let mut nachweis_id = None;
    let (lieferung, lieferant) = match art.as_str() {
        "ware" => {
            // Chapter 44 §1, 51: without valid evidence for the country no sale.
            let s = nachweis::stand(c, nr, land, z.jetzt)?;
            if s.lage.sperrt() {
                return Ok(Err((
                    "K-02",
                    format!("derzeit nicht bestellbar, {}", s.lage.text()),
                )));
            }
            nachweis_id = s.id;
            match lieferbar(c, nr, menge, z)? {
                Ok(t) => t,
                Err(t) => return Ok(Err(("K-07", t))),
            }
        }
        "dienstleistung" if preis.get::<_, bool>(4) => ("nach Vereinbarung".into(), None),
        "dienstleistung" => {
            return Ok(Err(("K-02", "vorübergehend nicht bestellbar".into())));
        }
        // Subscriptions need a contract, bundles their parts list: later modules.
        _ => {
            return Ok(Err((
                "K-02",
                "Abos und Pakete sind noch nicht auf Rechnung bestellbar".into(),
            )));
        }
    };

    let gruppe: String = artikel.get(3);
    let mindest = Bp(artikel.get::<_, i32>(4).into());
    let listen_netto = Cent(preis.get(1));
    let ust = Bp(preis.get::<_, i32>(2).into());
    let gestehung = Betrag(preis.get(3));
    let (bedingungen, festpreis) = bedingungen(c, kundennummer, nr, &gruppe)?;
    let e = kondition::endpreis(listen_netto, gestehung, mindest, ust, menge, &bedingungen)
        .map_err(|e| e.to_string())?;
    // An agreed price wins if it is lower, but never goes below the minimum surcharge.
    let untergrenze = gestehung.plus_prozent(mindest).cent_auf();
    let einzel = match festpreis {
        Some(f) => e.netto.min(f.max(untergrenze)),
        None => e.netto,
    };
    let vereinbart = festpreis.map_or(e.rechnerisch_netto, |f| f.min(e.rechnerisch_netto));
    let anhebung = (vereinbart < untergrenze).then_some(Anhebung {
        vereinbart,
        mindest: untergrenze,
        festpreis: festpreis == Some(vereinbart),
    });
    let menge_i = i64::from(menge);
    let versand = match (
        artikel.get::<_, Option<i64>>(5),
        artikel.get::<_, Option<i64>>(6),
    ) {
        (Some(g), Some(v)) => Some(Versand {
            gewicht_g: g.saturating_mul(menge_i),
            volumen_mm3: v.saturating_mul(menge_i),
        }),
        _ => None,
    };
    Ok(Ok(Position {
        artikelnummer: nr.into(),
        bezeichnung: artikel.get(0),
        menge,
        preis_version: preis.get(0),
        listen_netto,
        einzel_netto: einzel,
        netto: Cent(einzel.0 * menge_i),
        ust,
        gestehung,
        ware: art == "ware",
        lieferung,
        artikel_revision: artikel.get(7),
        nachweis: nachweis_id,
        lieferant,
        versand,
        anhebung,
    }))
}

/// Quantity scale (item before group) and conditions of the customer.
fn bedingungen<C: GenericClient>(
    c: &mut C,
    kundennummer: &str,
    nr: &str,
    gruppe: &str,
) -> Result<(Bedingungen, Option<Cent>), String> {
    let zeilen = c
        .query(
            "SELECT ab_menge, rabatt_bp, artikelnummer IS NOT NULL FROM preis.staffel
              WHERE artikelnummer = $1 OR gruppe_id = $2",
            &[&nr, &gruppe],
        )
        .map_err(db)?;
    let eigene = zeilen.iter().any(|r| r.get(2));
    let staffeln = zeilen
        .iter()
        .filter(|r| r.get::<_, bool>(2) == eigene)
        .map(|r| Staffel {
            ab_menge: r.get::<_, i32>(0).unsigned_abs(),
            rabatt: Bp(r.get::<_, i32>(1).into()),
        })
        .collect();
    let mut b = Bedingungen {
        staffeln,
        ..Bedingungen::default()
    };
    let mut festpreis = None;
    for r in c
        .query(
            "SELECT rabatt_bp, festpreis_netto_cent FROM preis.kundenkondition
              WHERE kundennummer = $1
                AND (artikelnummer = $2 OR gruppe_id = $3
                     OR (artikelnummer IS NULL AND gruppe_id IS NULL))",
            &[&kundennummer, &nr, &gruppe],
        )
        .map_err(db)?
    {
        if let Some(r) = r.get::<_, Option<i32>>(0) {
            b.kundenrabatte.push(Bp(r.into()));
        }
        festpreis = festpreis.or(r.get::<_, Option<i64>>(1).map(Cent));
    }
    Ok((b, festpreis))
}

/// K-07 for the whole quantity: own stock, the rest from a supplier who reports enough of it.
/// Result: text for the customer, and that supplier.
fn lieferbar<C: GenericClient>(
    c: &mut C,
    nr: &str,
    menge: u32,
    z: &Zeit,
) -> Result<Result<(String, Option<String>), String>, String> {
    let v = lager::verfuegbarkeit(c, nr, z)?;
    let menge = i64::from(menge);
    let frei = match v {
        Verfuegbarkeit::AufLager { menge: m } if m >= menge => {
            return Ok(Ok(("Auf Lager".into(), None)));
        }
        Verfuegbarkeit::AufLager { menge: m } => m,
        Verfuegbarkeit::Lieferbar { .. } => 0,
        _ => return Ok(Err(v.text())),
    };
    let quellen: Vec<_> = katalog::quellen(c, nr)?
        .into_iter()
        .map(|(q, _)| q)
        .filter(|q| q.bestand >= menge - frei)
        .collect();
    let rest = ppc_lager::verfuegbarkeit(0, &quellen, None, z.jetzt);
    Ok(match &rest {
        Verfuegbarkeit::Lieferbar { lieferant, .. } => Ok((rest.text(), Some(lieferant.clone()))),
        _ => Err(format!("{menge} Stück sind derzeit nicht verfügbar")),
    })
}

#[cfg(test)]
mod tests {
    use super::dezimal;

    #[test]
    fn grenzen_als_text() {
        assert_eq!(dezimal(500_000, 6), "0,5");
        assert_eq!(dezimal(250_000, 3), "250");
        assert_eq!(dezimal(1_250, 3), "1,25");
        assert_eq!(dezimal(5, 3), "0,005");
    }
}
