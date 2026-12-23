//! Settings of the business (migration 0025, schema `betrieb`): when PPC can be reached, and the
//! highest limits per order. Both can change at any time, so nothing of it is fixed in the code.

use jiff::Timestamp;
use jiff::civil::Date;
use postgres::GenericClient;
use ppc_katalog::db::{Admin, Zeit};
use ppc_preis::Cent;
use ppc_uhr::kalender::{Erreichbarkeit, Land};
use serde_json::{Value, json};

use crate::{Kundenart, admin_aktion, db};

/// Opening hours for approvals, shipping and new users.
pub fn erreichbarkeit<C: GenericClient>(c: &mut C) -> Result<Erreichbarkeit, String> {
    let r = c
        .query_one(
            "SELECT tage, von, bis, feiertage FROM betrieb.erreichbarkeit",
            &[],
        )
        .map_err(db)?;
    Ok(Erreichbarkeit {
        tage: r.get(0),
        von: r.get(1),
        bis: r.get(2),
        feiertage: r
            .get::<_, Vec<String>>(3)
            .iter()
            .map(|l| Land::aus_text(l).ok_or_else(|| format!("unbekannter Wert {l}")))
            .collect::<Result<_, _>>()?,
    })
}

fn erreichbarkeit_json(e: &Erreichbarkeit) -> Value {
    json!({
        "tage": e.tage,
        "von": e.von.to_string(),
        "bis": e.bis.to_string(),
        "feiertage": e.feiertage.iter().map(|l| l.als_text()).collect::<Vec<_>>(),
    })
}

/// Changes the opening hours (admin level 3). Deadlines already running stay as they are.
pub fn erreichbarkeit_setzen<C: GenericClient>(
    c: &mut C,
    neu: &Erreichbarkeit,
    grund: &str,
    a: &Admin,
    z: &Zeit,
) -> Result<(), String> {
    let alt = erreichbarkeit(c)?;
    let laender: Vec<&str> = neu.feiertage.iter().map(|l| l.als_text()).collect();
    c.execute(
        "UPDATE betrieb.erreichbarkeit SET tage = $1, von = $2, bis = $3, feiertage = $4",
        &[&neu.tage, &neu.von, &neu.bis, &laender],
    )
    .map_err(db)?;
    aendern(
        c,
        "betrieb.erreichbarkeit",
        json!({"alt": erreichbarkeit_json(&alt), "neu": erreichbarkeit_json(neu)}),
        grund,
        a,
        z,
    )
}

fn aendern<C: GenericClient>(
    c: &mut C,
    aktion: &str,
    details: Value,
    grund: &str,
    a: &Admin,
    z: &Zeit,
) -> Result<(), String> {
    admin_aktion(c, a, 3, aktion, grund, "BETRIEB:vorgabe", details, z).map(|_| ())
}

/// How an order is paid, as far as the limits differ.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Zahlart {
    Rechnung,
    /// Bank transfer before delivery, SEPA.
    Ueberweisung,
    /// Card, Klarna and PayPal (O-108).
    Stripe,
}

/// Highest limits per order. Amounts are gross.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Hoechstgrenzen {
    pub rechnung: Cent,
    pub online: Cent,
    /// Private customers with card, Klarna or PayPal.
    pub karte_privat: Cent,
    pub volumen_cm3: i64,
    pub gewicht_g: i64,
}

impl Hoechstgrenzen {
    pub fn betrag(&self, zahlart: Zahlart, art: Kundenart) -> Cent {
        match (zahlart, art) {
            (Zahlart::Rechnung, _) => self.rechnung,
            (Zahlart::Stripe, Kundenart::Privat) => self.karte_privat.min(self.online),
            (Zahlart::Ueberweisung | Zahlart::Stripe, _) => self.online,
        }
    }

    fn als_json(&self) -> Value {
        json!({
            "rechnung_cent": self.rechnung.0.to_string(),
            "online_cent": self.online.0.to_string(),
            "karte_privat_cent": self.karte_privat.0.to_string(),
            "volumen_cm3": self.volumen_cm3.to_string(),
            "gewicht_g": self.gewicht_g.to_string(),
        })
    }
}

pub fn hoechstgrenzen<C: GenericClient>(c: &mut C) -> Result<Hoechstgrenzen, String> {
    let r = c
        .query_one(
            "SELECT rechnung_cent, online_cent, karte_privat_cent, volumen_cm3, gewicht_g
               FROM betrieb.hoechstgrenze",
            &[],
        )
        .map_err(db)?;
    Ok(Hoechstgrenzen {
        rechnung: Cent(r.get(0)),
        online: Cent(r.get(1)),
        karte_privat: Cent(r.get(2)),
        volumen_cm3: r.get(3),
        gewicht_g: r.get(4),
    })
}

/// Changes the general limits (admin level 3).
pub fn hoechstgrenzen_setzen<C: GenericClient>(
    c: &mut C,
    neu: &Hoechstgrenzen,
    grund: &str,
    a: &Admin,
    z: &Zeit,
) -> Result<(), String> {
    let alt = hoechstgrenzen(c)?;
    c.execute(
        "UPDATE betrieb.hoechstgrenze SET rechnung_cent = $1, online_cent = $2,
                karte_privat_cent = $3, volumen_cm3 = $4, gewicht_g = $5",
        &[
            &neu.rechnung.0,
            &neu.online.0,
            &neu.karte_privat.0,
            &neu.volumen_cm3,
            &neu.gewicht_g,
        ],
    )
    .map_err(db)?;
    aendern(
        c,
        "betrieb.hoechstgrenze",
        json!({"alt": alt.als_json(), "neu": neu.als_json()}),
        grund,
        a,
        z,
    )
}

/// What applies to one order of this customer: the general limits, or the agreed ones if they are
/// higher.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Bestellgrenzen {
    pub betrag: Cent,
    pub volumen_cm3: i64,
    pub gewicht_g: i64,
}

pub fn grenzen_fuer<C: GenericClient>(
    c: &mut C,
    kundennummer: &str,
    art: Kundenart,
    zahlart: Zahlart,
    datum: Date,
) -> Result<Bestellgrenzen, String> {
    let g = hoechstgrenzen(c)?;
    let mut b = Bestellgrenzen {
        betrag: g.betrag(zahlart, art),
        volumen_cm3: g.volumen_cm3,
        gewicht_g: g.gewicht_g,
    };
    if let Some(r) = c
        .query_opt(
            "SELECT betrag_cent, volumen_cm3, gewicht_g FROM kunde.vereinbarung
              WHERE kundennummer = $1 AND gueltig_bis >= $2",
            &[&kundennummer, &datum],
        )
        .map_err(db)?
    {
        let v = |i: usize| r.get::<_, Option<i64>>(i).unwrap_or(0);
        b.betrag = b.betrag.max(Cent(v(0)));
        b.volumen_cm3 = b.volumen_cm3.max(v(1));
        b.gewicht_g = b.gewicht_g.max(v(2));
    }
    Ok(b)
}

/// `08.02.2027 09:00` in Vienna.
pub fn ortszeit(t: Timestamp) -> Result<String, String> {
    t.in_tz("Europe/Vienna")
        .map(|z| z.strftime("%d.%m.%Y %H:%M").to_string())
        .map_err(|e| e.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    /// 2,000 € on invoice, 5,000 € online, 1,000 € for private customers with card, Klarna, PayPal.
    #[test]
    fn grenze_je_zahlart() {
        let g = Hoechstgrenzen {
            rechnung: Cent(200_000),
            online: Cent(500_000),
            karte_privat: Cent(100_000),
            volumen_cm3: 500_000,
            gewicht_g: 250_000,
        };
        for (zahlart, firma, privat) in [
            (Zahlart::Rechnung, 200_000, 200_000),
            (Zahlart::Ueberweisung, 500_000, 500_000),
            (Zahlart::Stripe, 500_000, 100_000),
        ] {
            assert_eq!(g.betrag(zahlart, Kundenart::Firma), Cent(firma));
            assert_eq!(g.betrag(zahlart, Kundenart::Privat), Cent(privat));
        }
    }
}
