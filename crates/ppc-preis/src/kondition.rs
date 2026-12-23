// Co-author: OpenAI Codex
//! Final price at the cash register (ShopPlan, chap. 07 "Discounts and surcharges", chap. 35
//! SV-09).
//!
//! Fixed order: Scale (product level) → Customer → Action → Number type.
//!
//! * Der **highest** Customer discount wins; add discounts of the same level
//!   Not yourself.
//! * The minimum premium shall be: **before** the payment method discount.
//! * Pay-type discount yes, pay-type surcharge never (§ 56 para. 3 ZaDiG 2018).
//! * Seasons only from quantities above 10 pieces (SV-09).
//! * A strike price for actions only against the lowest price of the
//!   For the last 30 days (§ 9a PrAG), see [`tiefstpreis_30_tage`].

use jiff::{SignedDuration, Timestamp};
use serde::{Deserialize, Serialize};

use crate::{Betrag, Bp, Cent};

/// The smallest amount from which a season may be valid (SV-09: "over 10 pieces").
pub const STAFFEL_AB_MIN: u32 = 11;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct Staffel {
    pub ab_menge: u32,
    pub rabatt: Bp,
}

/// What's the cash register for a position?
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
pub struct Bedingungen {
    pub staffeln: Vec<Staffel>,
    /// All matching customer discounts (customer, customer per item, customer per group).
    pub kundenrabatte: Vec<Bp>,
    pub aktion: Option<Bp>,
    pub zahlart: Option<Bp>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct Endpreis {
    pub listen_netto: Cent,
    pub staffel: Bp,
    pub kunde: Bp,
    pub aktion: Bp,
    /// Net after the discounts, before raising to the minimum price.
    pub rechnerisch_netto: Cent,
    /// Net before the payment method discount (after raising to the minimum price).
    pub vor_zahlart_netto: Cent,
    pub mindestaufschlag_angehoben: bool,
    pub zahlart: Bp,
    /// Net per unit.
    pub netto: Cent,
    /// Gross per unit, commercial on cents.
    pub brutto: Cent,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Fehler {
    StaffelZuKlein(u32),
    Rabatt(&'static str, Bp),
    MengeNull,
}

impl std::fmt::Display for Fehler {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Fehler::StaffelZuKlein(m) => {
                write!(f, "Staffel ab {m} Stück: erst ab {STAFFEL_AB_MIN} erlaubt")
            }
            Fehler::Rabatt(n, b) => write!(f, "{n}-Rabatt {} bp außerhalb 0..9000", b.0),
            Fehler::MengeNull => f.write_str("Menge 0"),
        }
    }
}

impl std::error::Error for Fehler {}

fn rabatt_ok(name: &'static str, b: Bp) -> Result<Bp, Fehler> {
    if (0..=9_000).contains(&b.0) {
        Ok(b)
    } else {
        Err(Fehler::Rabatt(name, b))
    }
}

/// Checks seasons when creating (Admin app).
pub fn staffeln_pruefen(s: &[Staffel]) -> Result<(), Fehler> {
    for st in s {
        if st.ab_menge < STAFFEL_AB_MIN {
            return Err(Fehler::StaffelZuKlein(st.ab_menge));
        }
        rabatt_ok("Staffel", st.rabatt)?;
    }
    Ok(())
}

/// Calculates the final price per unit.
pub fn endpreis(
    listen_netto: Cent,
    gestehung: Betrag,
    mindestaufschlag: Bp,
    ust: Bp,
    menge: u32,
    b: &Bedingungen,
) -> Result<Endpreis, Fehler> {
    if menge == 0 {
        return Err(Fehler::MengeNull);
    }
    staffeln_pruefen(&b.staffeln)?;
    let staffel = b
        .staffeln
        .iter()
        .filter(|s| s.ab_menge <= menge)
        .max_by_key(|s| s.ab_menge)
        .map_or(Bp(0), |s| s.rabatt);
    let mut kunde = Bp(0);
    for k in &b.kundenrabatte {
        kunde = kunde.max(rabatt_ok("Kunden", *k)?);
    }
    let aktion = rabatt_ok("Aktions", b.aktion.unwrap_or_default())?;
    let zahlart = rabatt_ok("Zahlart", b.zahlart.unwrap_or_default())?;

    let nach = listen_netto
        .minus_prozent(staffel)
        .minus_prozent(kunde)
        .minus_prozent(aktion);
    let mindest = gestehung.plus_prozent(mindestaufschlag).cent_auf();
    let angehoben = nach < mindest;
    let vor_zahlart = nach.max(mindest);
    let netto = vor_zahlart.minus_prozent(zahlart);
    Ok(Endpreis {
        listen_netto,
        staffel,
        kunde,
        aktion,
        rechnerisch_netto: nach,
        vor_zahlart_netto: vor_zahlart,
        mindestaufschlag_angehoben: angehoben,
        zahlart,
        netto,
        brutto: netto.plus_prozent(ust),
    })
}

/// Lowest price of the last 30 days before `jetzt` (§ 9a PrAG).
///
/// `verlauf`: (valid, gross), assorted. The price applied at the beginning of the period is
/// included. `None`, if there was no price during the period (then no penalty is allowed).
pub fn tiefstpreis_30_tage(verlauf: &[(Timestamp, Cent)], jetzt: Timestamp) -> Option<Cent> {
    let beginn = jetzt
        .checked_sub(SignedDuration::from_hours(24 * 30))
        .ok()?;
    let mut v: Vec<_> = verlauf.iter().filter(|(t, _)| *t <= jetzt).collect();
    v.sort_by_key(|(t, _)| *t);
    let start = v.iter().rev().find(|(t, _)| *t <= beginn).map(|(_, p)| *p);
    let im_zeitraum = v.iter().filter(|(t, _)| *t > beginn).map(|(_, p)| *p);
    start.into_iter().chain(im_zeitraum).min()
}

/// Can a promotional prize with a strike prize be advertised? Result: the allowed strike price
/// (30-day low price) if the promotion price is lower.
pub fn streichpreis(
    verlauf: &[(Timestamp, Cent)],
    jetzt: Timestamp,
    aktionspreis: Cent,
) -> Option<Cent> {
    tiefstpreis_30_tage(verlauf, jetzt).filter(|t| aktionspreis < *t)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::UST_AT;

    fn b() -> Bedingungen {
        Bedingungen::default()
    }

    #[test]
    fn reihenfolge_und_hoechster_kundenrabatt() {
        let x = Bedingungen {
            staffeln: vec![
                Staffel {
                    ab_menge: 11,
                    rabatt: Bp(200),
                },
                Staffel {
                    ab_menge: 25,
                    rabatt: Bp(400),
                },
            ],
            kundenrabatte: vec![Bp(300), Bp(500)],
            aktion: Some(Bp(1000)),
            zahlart: Some(Bp(200)),
        };
        let e = endpreis(Cent(100_000), Betrag(5_000_000), Bp(800), UST_AT, 30, &x).unwrap();
        // 1000 × 0,96 = 960 → × 0,95 = 912 → × 0,90 = 820,80 → × 0,98 = 804,38.
        assert_eq!(e.staffel, Bp(400));
        assert_eq!(e.kunde, Bp(500));
        assert_eq!(e.vor_zahlart_netto, Cent(82_080));
        assert_eq!(e.netto, Cent(80_438));
        assert_eq!(e.brutto, Cent(96_526));
        // Under 11 pieces no season.
        let e = endpreis(Cent(100_000), Betrag(5_000_000), Bp(800), UST_AT, 10, &x).unwrap();
        assert_eq!(e.staffel, Bp(0));
    }

    #[test]
    fn mindestaufschlag_vor_zahlart() {
        let x = Bedingungen {
            kundenrabatte: vec![Bp(2000)],
            zahlart: Some(Bp(300)),
            ..b()
        };
        // List 120, production 100, minimum surcharge 8%: 96 → 108, then −3 % = 104.76.
        let e = endpreis(Cent(12_000), Betrag(1_000_000), Bp(800), UST_AT, 1, &x).unwrap();
        assert!(e.mindestaufschlag_angehoben);
        assert_eq!(e.vor_zahlart_netto, Cent(10_800));
        assert_eq!(e.netto, Cent(10_476));
    }

    #[test]
    fn staffel_ab_11_und_kein_aufschlag() {
        let x = Bedingungen {
            staffeln: vec![Staffel {
                ab_menge: 10,
                rabatt: Bp(100),
            }],
            ..b()
        };
        assert_eq!(
            endpreis(Cent(100), Betrag(1), Bp(0), UST_AT, 20, &x),
            Err(Fehler::StaffelZuKlein(10))
        );
        // Negative number type "Discount" would be an extra charge: prohibited.
        let x = Bedingungen {
            zahlart: Some(Bp(-100)),
            ..b()
        };
        assert!(endpreis(Cent(100), Betrag(1), Bp(0), UST_AT, 1, &x).is_err());
    }

    #[test]
    fn tiefstpreis_ueber_30_tage() {
        let jetzt: Timestamp = "2027-03-31T12:00:00Z".parse().unwrap();
        let t = |s: &str| s.parse::<Timestamp>().unwrap();
        let v = vec![
            (t("2027-01-01T00:00:00Z"), Cent(9_990)), // galt zu Beginn des Zeitraums
            (t("2027-03-10T00:00:00Z"), Cent(10_990)),
            (t("2027-03-20T00:00:00Z"), Cent(11_990)),
        ];
        assert_eq!(tiefstpreis_30_tage(&v, jetzt), Some(Cent(9_990)));
        // An older, even lower price no longer counts.
        let mut v2 = v.clone();
        v2.insert(0, (t("2026-12-01T00:00:00Z"), Cent(5_000)));
        assert_eq!(tiefstpreis_30_tage(&v2, jetzt), Some(Cent(9_990)));
        // Action 99,90 is not below the lowest price: no penalty.
        assert_eq!(streichpreis(&v, jetzt, Cent(9_990)), None);
        assert_eq!(streichpreis(&v, jetzt, Cent(8_990)), Some(Cent(9_990)));
        assert_eq!(tiefstpreis_30_tage(&[], jetzt), None);
    }
}
