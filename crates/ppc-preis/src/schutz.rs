// Co-author: OpenAI Codex
//! Protection rules for new prices (ShopPlan, chap. 07 "Protection rules", chap. 47 A-25/A-26).
//!
//! A new prize will be **Automatic** published if:
//!
//! 1. within ±5 % of the **last manually released
//!    Reference price** (correction 1.0.5),
//! 2. meets the minimum premium; and
//! 3. no anomaly shows (price 0, jump over current price
//!    The average temperature is about .
//!
//! Otherwise, a **Proposal** for release (A-26, admin level 3). Without reference price (new
//! article) the admin always decides. Not released after 24 hours: the old price remains; if the
//! new purchase price no longer holds the minimum surcharge, the article is "temporarily not
//! available" until the decision is taken (O-94).

use jiff::SignedDuration;
use serde::{Deserialize, Serialize};

use crate::kalkulation::mindestaufschlag_erfuellt;
use crate::{Betrag, Bp, Cent};

/// Thresholds; standard according to plan.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct Schwellen {
    /// Automatic only within ± this value against the reference price (5%).
    pub automatik: Bp,
    /// From this jump against the current price it is an anomaly and always needs manual release:
    /// over 20% (Wolfgang Preier, 10.12.2026).
    pub sprung: Bp,
}

impl Default for Schwellen {
    fn default() -> Self {
        Self {
            automatik: Bp(500),
            sprung: Bp(2000),
        }
    }
}

/// Time limit for manual release (A-26).
pub const FREIGABE_FRIST: SignedDuration = SignedDuration::from_hours(24);

/// Why a price is not published automatically.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "grund", rename_all = "snake_case")]
pub enum Grund {
    /// No manually released reference price yet.
    KeinReferenzpreis,
    /// Deviation from the reference price above the automatic threshold.
    UeberSchwelle { abweichung_bp: i64 },
    /// Minimum surcharge not met.
    Mindestaufschlag,
    /// Jump against the current price above the jump threshold.
    Preissprung { abweichung_bp: i64 },
    /// Price 0 or negative.
    PreisNull,
}

impl Grund {
    pub fn text(&self) -> String {
        match self {
            Grund::KeinReferenzpreis => "erster Preis, noch kein Referenzpreis".into(),
            Grund::UeberSchwelle { abweichung_bp } => {
                format!("{} gegen den Referenzpreis", prozent_text(*abweichung_bp))
            }
            Grund::Mindestaufschlag => "Mindestaufschlag nicht erfüllt".into(),
            Grund::Preissprung { abweichung_bp } => {
                format!(
                    "Preissprung {} gegen den aktuellen Preis",
                    prozent_text(*abweichung_bp)
                )
            }
            Grund::PreisNull => "Preis 0".into(),
        }
    }
}

fn prozent_text(bp: i64) -> String {
    let a = bp.unsigned_abs();
    format!(
        "{}{},{:02} %",
        if bp < 0 { "−" } else { "+" },
        a / 100,
        a % 100
    )
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "entscheidung", content = "gruende", rename_all = "snake_case")]
pub enum Entscheidung {
    /// Same price as published: nothing to do.
    Unveraendert,
    Automatisch,
    Vorschlag(Vec<Grund>),
}

/// What is known for a new price (everything gross).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Lage {
    pub neu: Cent,
    pub aktuell: Option<Cent>,
    pub referenz: Option<Cent>,
    pub mindestaufschlag_erfuellt: bool,
}

pub fn entscheiden(l: &Lage, s: &Schwellen) -> Entscheidung {
    if l.aktuell == Some(l.neu) {
        return Entscheidung::Unveraendert;
    }
    let mut g = Vec::new();
    if l.neu.0 <= 0 {
        g.push(Grund::PreisNull);
    }
    if !l.mindestaufschlag_erfuellt {
        g.push(Grund::Mindestaufschlag);
    }
    if let Some(a) = l.aktuell.and_then(|a| Bp::abweichung(a.0, l.neu.0))
        && a.0.abs() > s.sprung.0
    {
        g.push(Grund::Preissprung { abweichung_bp: a.0 });
    }
    match l.referenz.and_then(|r| Bp::abweichung(r.0, l.neu.0)) {
        None => g.push(Grund::KeinReferenzpreis),
        Some(a) if a.0.abs() > s.automatik.0 => g.push(Grund::UeberSchwelle { abweichung_bp: a.0 }),
        Some(_) => {}
    }
    if g.is_empty() {
        Entscheidung::Automatisch
    } else {
        Entscheidung::Vorschlag(g)
    }
}

/// Folge, wenn ein Vorschlag nach [`FREIGABE_FRIST`] not decided.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum NachFrist {
    /// The old price remains.
    AlterPreisBleibt,
    /// Old price would not keep the minimum surcharge with the new purchase: temporarily not
    /// ordered until the decision (O-94).
    VoruebergehendNichtBestellbar,
}

pub fn nach_frist(alter_netto: Cent, neue_gestehung: Betrag, mindestaufschlag: Bp) -> NachFrist {
    if mindestaufschlag_erfuellt(alter_netto, neue_gestehung, mindestaufschlag) {
        NachFrist::AlterPreisBleibt
    } else {
        NachFrist::VoruebergehendNichtBestellbar
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn lage(neu: i64, aktuell: Option<i64>, referenz: Option<i64>) -> Lage {
        Lage {
            neu: Cent(neu),
            aktuell: aktuell.map(Cent),
            referenz: referenz.map(Cent),
            mindestaufschlag_erfuellt: true,
        }
    }

    #[test]
    fn pre_01_schritte_gegen_referenzpreis() {
        let s = Schwellen::default();
        // Reference 100,00 manually released. +4 % automatically.
        assert_eq!(
            entscheiden(&lage(10_400, Some(10_000), Some(10_000)), &s),
            Entscheidung::Automatisch
        );
        // Again +4 % (108.16): against the current price only +4 %, against the reference but +8.16
        // % → proposal. The threshold doesn't move.
        assert_eq!(
            entscheiden(&lage(10_816, Some(10_400), Some(10_000)), &s),
            Entscheidung::Vorschlag(vec![Grund::UeberSchwelle { abweichung_bp: 816 }])
        );
        // Exactly 5% goes automatically, even down.
        assert_eq!(
            entscheiden(&lage(9_500, Some(10_000), Some(10_000)), &s),
            Entscheidung::Automatisch
        );
    }

    #[test]
    fn imp_02_preissprung_und_null() {
        let s = Schwellen::default();
        let e = entscheiden(&lage(14_000, Some(10_000), Some(10_000)), &s);
        assert_eq!(
            e,
            Entscheidung::Vorschlag(vec![
                Grund::Preissprung {
                    abweichung_bp: 4000
                },
                Grund::UeberSchwelle {
                    abweichung_bp: 4000
                },
            ])
        );
        let e = entscheiden(
            &Lage {
                mindestaufschlag_erfuellt: false,
                ..lage(0, Some(10_000), Some(10_000))
            },
            &s,
        );
        let Entscheidung::Vorschlag(g) = e else {
            panic!("{e:?}")
        };
        assert!(g.contains(&Grund::PreisNull));
        assert!(g.contains(&Grund::Mindestaufschlag));
    }

    #[test]
    fn sprungschwelle_20_prozent() {
        let s = Schwellen::default();
        assert_eq!(s.sprung, Bp(2000));
        // Exactly 20% is not a jump yet (but over 5% against the reference).
        assert_eq!(
            entscheiden(&lage(12_000, Some(10_000), Some(10_000)), &s),
            Entscheidung::Vorschlag(vec![Grund::UeberSchwelle {
                abweichung_bp: 2000
            }])
        );
        // +25% and −21% are jumps.
        let Entscheidung::Vorschlag(g) = entscheiden(&lage(12_500, Some(10_000), Some(12_500)), &s)
        else {
            panic!()
        };
        assert_eq!(
            g,
            vec![Grund::Preissprung {
                abweichung_bp: 2500
            }]
        );
        let Entscheidung::Vorschlag(g) = entscheiden(&lage(7_900, Some(10_000), Some(7_900)), &s)
        else {
            panic!()
        };
        assert_eq!(
            g,
            vec![Grund::Preissprung {
                abweichung_bp: -2100
            }]
        );
    }

    #[test]
    fn erster_preis_und_unveraendert() {
        let s = Schwellen::default();
        assert_eq!(
            entscheiden(&lage(10_000, None, None), &s),
            Entscheidung::Vorschlag(vec![Grund::KeinReferenzpreis])
        );
        assert_eq!(
            entscheiden(&lage(10_000, Some(10_000), Some(9_000)), &s),
            Entscheidung::Unveraendert
        );
        assert_eq!(
            Grund::UeberSchwelle {
                abweichung_bp: -816
            }
            .text(),
            "−8,16 % gegen den Referenzpreis"
        );
    }

    #[test]
    fn o_94_nach_frist() {
        // Old price 110,00 net; production rises to 104 → minimum 112,32.
        assert_eq!(
            nach_frist(Cent(11_000), Betrag(1_040_000), Bp(800)),
            NachFrist::VoruebergehendNichtBestellbar
        );
        assert_eq!(
            nach_frist(Cent(11_000), Betrag(1_000_000), Bp(800)),
            NachFrist::AlterPreisBleibt
        );
    }
}
