// Co-author: OpenAI Codex
//! Supplier choice (ShopPlan, chap. 48 §4.2, replaces chap. 42 §4; O-99).
//!
//! 1. Candidates: Authorised suppliers (assigned, not approved)
//!    gesperrt) mit Lagerstand > 0 oder bestätigter Lieferzeit, aktueller
//!    Message (not older than twice the feed interval) and without rejecting this line.
//! 2. Only the best existing category (smallest rank).
//! 3. In this, the parties who hold the promised date, with the lowest effective
//!    EK; nobody holds the date, the fastest.
//! 4. None of them stay in the category, the next worse.
//!
//! The calculation calculates with the supplier, which this rule **today** (without appointment:
//! the cheapest of the best category).

use jiff::{SignedDuration, Timestamp};
use serde::{Deserialize, Serialize};

use crate::Betrag;

/// Rankings of the three basic categories; more can be added in between.
pub const BEVORZUGT: u16 = 100;
pub const NUR_WENN_NOETIG: u16 = 200;
pub const VERMEIDEN: u16 = 300;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Quelle {
    pub lieferant: String,
    /// Category rank (per article possible differently); smaller = better.
    pub kategorie: u16,
    pub gesperrt: bool,
    pub zuordnung_bestaetigt: bool,
    /// Date of last message (feed run).
    pub stand: Timestamp,
    /// Feed interval; outdated after double (Ch. 07).
    pub intervall: SignedDuration,
    pub bestand: i64,
    /// Delivery time confirmed by the supplier, even without stock.
    pub lieferzeit_bestaetigt: bool,
    pub liefertage: u32,
    pub effektiver_ek: Betrag,
    /// He already rejected this line of orders.
    pub abgelehnt: bool,
}

impl Quelle {
    /// Reporting younger than double interval?
    pub fn aktuell(&self, jetzt: Timestamp) -> bool {
        let alter = jetzt.duration_since(self.stand);
        alter >= SignedDuration::ZERO && alter <= self.intervall * 2
    }

    pub fn kandidat(&self, jetzt: Timestamp) -> bool {
        !self.gesperrt
            && self.zuordnung_bestaetigt
            && !self.abgelehnt
            && (self.bestand > 0 || self.lieferzeit_bestaetigt)
            && self.aktuell(jetzt)
    }
}

/// Select the supplier. `zugesagt_tage`: agreed delivery date in days from today; `None` for the
/// calculation (then the cheapest).
pub fn waehlen(
    quellen: &[Quelle],
    jetzt: Timestamp,
    zugesagt_tage: Option<u32>,
) -> Option<&Quelle> {
    let kandidaten: Vec<&Quelle> = quellen.iter().filter(|q| q.kandidat(jetzt)).collect();
    let beste = kandidaten.iter().map(|q| q.kategorie).min()?;
    let kat: Vec<&Quelle> = kandidaten
        .into_iter()
        .filter(|q| q.kategorie == beste)
        .collect();
    let halten: Vec<&Quelle> = kat
        .iter()
        .copied()
        .filter(|q| zugesagt_tage.is_none_or(|z| q.liefertage <= z))
        .collect();
    if halten.is_empty() {
        // No one holds the date: the fastest, with the lowest tie.
        kat.into_iter().min_by(|a, b| {
            (a.liefertage, a.effektiver_ek, &a.lieferant).cmp(&(
                b.liefertage,
                b.effektiver_ek,
                &b.lieferant,
            ))
        })
    } else {
        halten.into_iter().min_by(|a, b| {
            (a.effektiver_ek, a.liefertage, &a.lieferant).cmp(&(
                b.effektiver_ek,
                b.liefertage,
                &b.lieferant,
            ))
        })
    }
}

/// Status of a supplier's offer for the display (A-25 ZU).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Meldung {
    Aktuell,
    /// Older than the double interval: does not count anymore (IMP-03).
    Veraltet,
    /// Older than 48 h: "Availability is checked.
    VerfuegbarkeitWirdGeprueft,
}

pub fn meldung(q: &Quelle, jetzt: Timestamp) -> Meldung {
    let alter = jetzt.duration_since(q.stand);
    if alter > SignedDuration::from_hours(48) {
        Meldung::VerfuegbarkeitWirdGeprueft
    } else if q.aktuell(jetzt) {
        Meldung::Aktuell
    } else {
        Meldung::Veraltet
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn jetzt() -> Timestamp {
        "2027-02-01T10:00:00Z".parse().unwrap()
    }

    fn q(name: &str, kategorie: u16, tage: u32, ek: i64) -> Quelle {
        Quelle {
            lieferant: name.into(),
            kategorie,
            gesperrt: false,
            zuordnung_bestaetigt: true,
            stand: jetzt() - SignedDuration::from_mins(30),
            intervall: SignedDuration::from_hours(1),
            bestand: 5,
            lieferzeit_bestaetigt: false,
            liefertage: tage,
            effektiver_ek: Betrag(ek),
            abgelehnt: false,
        }
    }

    #[test]
    fn kategorie_vor_preis() {
        let v = vec![
            q("billig-vermeiden", VERMEIDEN, 1, 900),
            q("bevorzugt-teuer", BEVORZUGT, 2, 1_100),
            q("bevorzugt", BEVORZUGT, 3, 1_000),
            q("noetig", NUR_WENN_NOETIG, 1, 950),
        ];
        // Calculation: the cheapest of the best category (O-99).
        assert_eq!(waehlen(&v, jetzt(), None).unwrap().lieferant, "bevorzugt");
        // Appointment 2 days: only preferred-priced keeps him.
        assert_eq!(
            waehlen(&v, jetzt(), Some(2)).unwrap().lieferant,
            "bevorzugt-teuer"
        );
        // Date 1 day: none of the categories holds it → the fastest in it.
        assert_eq!(
            waehlen(&v, jetzt(), Some(1)).unwrap().lieferant,
            "bevorzugt-teuer"
        );
    }

    #[test]
    fn naechste_kategorie_wenn_keiner_bleibt() {
        let mut v = vec![
            q("a", BEVORZUGT, 2, 1_000),
            q("b", NUR_WENN_NOETIG, 2, 1_200),
        ];
        v[0].abgelehnt = true;
        assert_eq!(waehlen(&v, jetzt(), Some(3)).unwrap().lieferant, "b");
        v[1].gesperrt = true;
        assert!(waehlen(&v, jetzt(), Some(3)).is_none());
    }

    #[test]
    fn imp_03_veraltet_und_ohne_bestand() {
        let mut a = q("a", BEVORZUGT, 2, 1_000);
        a.stand = jetzt() - SignedDuration::from_mins(121);
        assert!(!a.aktuell(jetzt()));
        assert_eq!(meldung(&a, jetzt()), Meldung::Veraltet);
        a.stand = jetzt() - SignedDuration::from_hours(49);
        assert_eq!(meldung(&a, jetzt()), Meldung::VerfuegbarkeitWirdGeprueft);
        let mut b = q("b", BEVORZUGT, 2, 1_000);
        b.bestand = 0;
        assert!(!b.kandidat(jetzt()));
        b.lieferzeit_bestaetigt = true;
        assert!(b.kandidat(jetzt()));
        let mut c = q("c", BEVORZUGT, 2, 1_000);
        c.zuordnung_bestaetigt = false;
        assert!(waehlen(&[a, c], jetzt(), None).is_none());
    }
}
