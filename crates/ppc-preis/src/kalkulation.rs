// Co-author: OpenAI Codex
//! Calculation of the list price (ShopPlan, chap. 07 "Source selection and calculation").
//!
//! ```text
//! Effektiver EK   = EK netto + Zuschläge des Distributors − Rabatte und Boni des Lieferanten
//! Gestehungspreis = Effektiver EK + Zoll + Transport je Einheit + Paketabgabe
//! Listenpreis netto (roh) = Gestehungspreis × (1 + Aufschlag) − Produktrabatt − Gruppenrabatt
//! Mindestaufschlag: Listenpreis netto ≥ Gestehungspreis × (1 + Mindestaufschlag)
//! Rundung: Bruttopreis aufrunden (Standard „…9,90“), Netto = Brutto ÷ (1 + USt)
//! ```
//!
//! Lager- und interne Kosten werden weder verrechnet noch berücksichtigt
//! (Vorgabe 6.12.2026); jeder der vier Bestandteile des Gestehungspreises
//! steht einzeln im Ergebnis (für KOSTEN_ZUGEORDNET).

use serde::{Deserialize, Serialize};

use crate::{Betrag, Bp, Cent, div_auf, div_runden};

/// The purchase side of an offer, all net per unit.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub struct Kosten {
    pub ek_netto: Betrag,
    /// The distribution is a small company with a total of . B. The Commission has also proposed a
    /// new directive on the protection of the environment.
    pub zuschlaege: Betrag,
    /// Discounts and bonuses of the supplier per unit (positively indicated).
    pub rabatte_boni: Betrag,
    pub zoll: Betrag,
    /// Share of transport costs per unit.
    pub transport: Betrag,
    /// The tax is paid by the tax authorities. Package delivery if it occurs.
    pub paketabgabe: Betrag,
}

impl Kosten {
    pub fn effektiver_ek(&self) -> Betrag {
        Betrag(self.ek_netto.0 + self.zuschlaege.0 - self.rabatte_boni.0)
    }

    pub fn gestehung(&self) -> Betrag {
        Betrag(self.effektiver_ek().0 + self.zoll.0 + self.transport.0 + self.paketabgabe.0)
    }
}

/// Rounding of the gross price (always upwards to keep the minimum surcharge).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Rundung {
    /// "...9,90: 9,90 / 19,90 / 29,90 ... (Plan, chap. 07, standard).
    #[default]
    Neun90,
    /// „…,90“: 3,90 / 4,90 … (z. The Commission has decided to grant the aid to the French
    /// Government in the form of a loan from the State to the State.
    Komma90,
    /// All the way to the cent.
    Cent,
}

impl Rundung {
    /// The lowest price of this form, which is not included in the `c` The
    pub fn anwenden(self, c: Cent) -> Cent {
        let v = i128::from(c.0.max(0));
        let (schritt, rest) = match self {
            Rundung::Neun90 => (1000, 990),
            Rundung::Komma90 => (100, 90),
            Rundung::Cent => return Cent(c.0.max(0)),
        };
        let k = if v <= rest {
            0
        } else {
            div_auf(v - rest, schritt)
        };
        Cent((k * schritt + rest) as i64)
    }

    pub fn name(self) -> &'static str {
        match self {
            Rundung::Neun90 => "neun90",
            Rundung::Komma90 => "komma90",
            Rundung::Cent => "cent",
        }
    }
}

/// Calculation rule of an article (article values before group values, which merge makes the
/// caller).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct Regel {
    pub aufschlag: Bp,
    pub produktrabatt: Bp,
    pub gruppenrabatt: Bp,
    pub mindestaufschlag: Bp,
    pub ust: Bp,
    pub rundung: Rundung,
}

/// Result with all intermediate steps (journal, admin app).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct Kalkulation {
    pub effektiver_ek: Betrag,
    pub gestehung: Betrag,
    pub netto_roh: Betrag,
    pub mindestpreis_netto: Betrag,
    /// Has the price been raised to the minimum surcharge?
    pub mindestaufschlag_angehoben: bool,
    pub brutto: Cent,
    pub netto: Cent,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Fehler {
    /// Effective EC or production price not positive (price 0 from feed, A-25).
    GestehungNichtPositiv,
    /// Percentage outside the permitted range.
    Prozent(&'static str, Bp),
}

impl std::fmt::Display for Fehler {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Fehler::GestehungNichtPositiv => f.write_str("Gestehungspreis nicht positiv"),
            Fehler::Prozent(n, b) => write!(f, "{n} = {} bp außerhalb des Bereichs", b.0),
        }
    }
}

impl std::error::Error for Fehler {}

fn bereich(name: &'static str, b: Bp, min: i64, max: i64) -> Result<(), Fehler> {
    if b.0 < min || b.0 > max {
        Err(Fehler::Prozent(name, b))
    } else {
        Ok(())
    }
}

/// Calculates the list price.
pub fn rechnen(k: &Kosten, r: &Regel) -> Result<Kalkulation, Fehler> {
    bereich("aufschlag", r.aufschlag, 0, 100_000)?;
    bereich("produktrabatt", r.produktrabatt, 0, 9_000)?;
    bereich("gruppenrabatt", r.gruppenrabatt, 0, 9_000)?;
    bereich("mindestaufschlag", r.mindestaufschlag, 0, 100_000)?;
    bereich("ust", r.ust, 0, 5_000)?;
    let eek = k.effektiver_ek();
    let g = k.gestehung();
    if eek.0 <= 0 || g.0 <= 0 {
        return Err(Fehler::GestehungNichtPositiv);
    }
    let roh = g
        .plus_prozent(r.aufschlag)
        .minus_prozent(r.produktrabatt)
        .minus_prozent(r.gruppenrabatt);
    let mindest = g.plus_prozent(r.mindestaufschlag);
    let angehoben = roh < mindest;
    let netto_ziel = roh.max(mindest);
    // Gross from the net target, rounded up to cents, then to the rounding shape.
    let brutto_genau = netto_ziel.plus_prozent(r.ust);
    let mut brutto = r.rundung.anwenden(brutto_genau.cent_auf());
    let mut netto = netto_aus_brutto(brutto, r.ust);
    // The net rounded to cents can be just below the minimum price: then the next price level (a
    // few steps at the most).
    while netto.betrag() < mindest {
        brutto = r.rundung.anwenden(Cent(brutto.0 + 1));
        netto = netto_aus_brutto(brutto, r.ust);
    }
    Ok(Kalkulation {
        effektiver_ek: eek,
        gestehung: g,
        netto_roh: roh,
        mindestpreis_netto: mindest,
        mindestaufschlag_angehoben: angehoben,
        brutto,
        netto,
    })
}

/// Netto = Brutto ÷ (1 + USt), kaufmännisch auf Cent.
pub fn netto_aus_brutto(brutto: Cent, ust: Bp) -> Cent {
    Cent(div_runden(i128::from(brutto.0) * 10_000, i128::from(10_000 + ust.0)) as i64)
}

/// Does a net selling price keep the minimum surcharge?
pub fn mindestaufschlag_erfuellt(netto: Cent, gestehung: Betrag, mindest: Bp) -> bool {
    netto.betrag() >= gestehung.plus_prozent(mindest)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::UST_AT;

    fn regel() -> Regel {
        Regel {
            aufschlag: Bp(1500),
            produktrabatt: Bp(0),
            gruppenrabatt: Bp(0),
            mindestaufschlag: Bp(800),
            ust: UST_AT,
            rundung: Rundung::Neun90,
        }
    }

    #[test]
    fn rundung_formen() {
        assert_eq!(Rundung::Neun90.anwenden(Cent(1)), Cent(990));
        assert_eq!(Rundung::Neun90.anwenden(Cent(990)), Cent(990));
        assert_eq!(Rundung::Neun90.anwenden(Cent(991)), Cent(1990));
        assert_eq!(Rundung::Neun90.anwenden(Cent(12_345)), Cent(12_990));
        assert_eq!(Rundung::Neun90.anwenden(Cent(12_990)), Cent(12_990));
        assert_eq!(Rundung::Komma90.anwenden(Cent(320)), Cent(390));
        assert_eq!(Rundung::Komma90.anwenden(Cent(391)), Cent(490));
        assert_eq!(Rundung::Cent.anwenden(Cent(391)), Cent(391));
    }

    #[test]
    fn beispiel_monitor() {
        // EK 200,00 + 2,50 Tax − 4,00 Bonus, Transport 3,00 → Creation 201,50.
        let k = Kosten {
            ek_netto: Betrag(2_000_000),
            zuschlaege: Betrag(25_000),
            rabatte_boni: Betrag(40_000),
            transport: Betrag(30_000),
            ..Kosten::default()
        };
        let e = rechnen(&k, &regel()).unwrap();
        assert_eq!(e.effektiver_ek, Betrag(1_985_000));
        assert_eq!(e.gestehung, Betrag(2_015_000));
        // 201,50 × 1,15 = 231,725 net → gross 278,07 → 279,90.
        assert_eq!(e.netto_roh, Betrag(2_317_250));
        assert_eq!(e.brutto, Cent(27_990));
        assert_eq!(e.netto, Cent(23_325));
        assert!(!e.mindestaufschlag_angehoben);
        assert!(mindestaufschlag_erfuellt(e.netto, e.gestehung, Bp(800)));
    }

    #[test]
    fn mindestaufschlag_hebt_an() {
        let k = Kosten {
            ek_netto: Betrag(1_000_000),
            ..Kosten::default()
        };
        let r = Regel {
            aufschlag: Bp(1000),
            produktrabatt: Bp(500),
            gruppenrabatt: Bp(500),
            mindestaufschlag: Bp(800),
            rundung: Rundung::Cent,
            ..regel()
        };
        let e = rechnen(&k, &r).unwrap();
        // 100 × 1,10 × 0,95 × 0,95 = 99,275 < 108 → 108,00 netto, 129,60 brutto.
        assert!(e.mindestaufschlag_angehoben);
        assert_eq!(e.brutto, Cent(12_960));
        assert_eq!(e.netto, Cent(10_800));
    }

    #[test]
    fn mindestaufschlag_haelt_immer() {
        // Many combinations: net after rounding never below the minimum price.
        for ek in (100..200_000).step_by(997) {
            for rundung in [Rundung::Neun90, Rundung::Komma90, Rundung::Cent] {
                let k = Kosten {
                    ek_netto: Betrag(ek * 100),
                    ..Kosten::default()
                };
                let r = Regel {
                    aufschlag: Bp(0),
                    rundung,
                    ..regel()
                };
                let e = rechnen(&k, &r).unwrap();
                assert!(
                    mindestaufschlag_erfuellt(e.netto, e.gestehung, r.mindestaufschlag),
                    "ek {ek} {rundung:?} {e:?}"
                );
            }
        }
    }

    #[test]
    fn preis_null_wird_abgelehnt() {
        let k = Kosten::default();
        assert_eq!(rechnen(&k, &regel()), Err(Fehler::GestehungNichtPositiv));
        let r = Regel {
            produktrabatt: Bp(9_500),
            ..regel()
        };
        let k = Kosten {
            ek_netto: Betrag(10_000),
            ..Kosten::default()
        };
        assert!(matches!(rechnen(&k, &r), Err(Fehler::Prozent(..))));
    }
}
