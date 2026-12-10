//! Schutzregeln für neue Preise (ShopPlan Kap. 07 „Schutzregeln“, Kap. 47 A-25/A-26).
//!
//! Ein neuer Preis wird **automatisch** veröffentlicht, wenn er
//!
//! 1. innerhalb von ±5 % gegenüber dem **zuletzt manuell freigegebenen
//!    Referenzpreis** liegt (Korrektur 1.0.5),
//! 2. den Mindestaufschlag erfüllt und
//! 3. keine Anomalie zeigt (Preis 0, Sprung gegenüber dem aktuellen Preis
//!    über der Sprungschwelle).
//!
//! Sonst entsteht ein **Vorschlag** zur Freigabe (A-26, Admin-Stufe 3).
//! Ohne Referenzpreis (neuer Artikel) entscheidet immer der Admin.
//! Nicht freigegeben nach 24 h: der alte Preis bleibt; hält er mit dem neuen
//! Einkaufspreis den Mindestaufschlag nicht mehr, ist der Artikel bis zur
//! Entscheidung „vorübergehend nicht bestellbar“ (O-94).

use jiff::SignedDuration;
use serde::{Deserialize, Serialize};

use crate::kalkulation::mindestaufschlag_erfuellt;
use crate::{Betrag, Bp, Cent};

/// Schwellen; Standard laut Plan.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct Schwellen {
    /// Automatik nur innerhalb ± dieses Werts gegen den Referenzpreis (5 %).
    pub automatik: Bp,
    /// Ab diesem Sprung gegen den aktuellen Preis ist es eine Anomalie und braucht
    /// immer die manuelle Freigabe: über 20 % (Wolfgang Preier, 10.12.2026).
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

/// Frist für die manuelle Freigabe (A-26).
pub const FREIGABE_FRIST: SignedDuration = SignedDuration::from_hours(24);

/// Warum ein Preis nicht automatisch veröffentlicht wird.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "grund", rename_all = "snake_case")]
pub enum Grund {
    /// Noch kein manuell freigegebener Referenzpreis.
    KeinReferenzpreis,
    /// Abweichung gegen den Referenzpreis über der Automatik-Schwelle.
    UeberSchwelle { abweichung_bp: i64 },
    /// Mindestaufschlag nicht erfüllt.
    Mindestaufschlag,
    /// Sprung gegen den aktuellen Preis über der Sprungschwelle.
    Preissprung { abweichung_bp: i64 },
    /// Preis 0 oder negativ.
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
    /// Gleicher Preis wie veröffentlicht: nichts zu tun.
    Unveraendert,
    Automatisch,
    Vorschlag(Vec<Grund>),
}

/// Was zu einem neuen Preis bekannt ist (alles brutto).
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

/// Folge, wenn ein Vorschlag nach [`FREIGABE_FRIST`] nicht entschieden ist.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum NachFrist {
    /// Der alte Preis bleibt.
    AlterPreisBleibt,
    /// Alter Preis hielte mit dem neuen Einkauf den Mindestaufschlag nicht:
    /// vorübergehend nicht bestellbar bis zur Entscheidung (O-94).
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
        // Referenz 100,00 manuell freigegeben. +4 % automatisch.
        assert_eq!(
            entscheiden(&lage(10_400, Some(10_000), Some(10_000)), &s),
            Entscheidung::Automatisch
        );
        // Noch einmal +4 % (108,16): gegen den aktuellen Preis nur +4 %, gegen
        // die Referenz aber +8,16 % → Vorschlag. Die Schwelle wandert nicht mit.
        assert_eq!(
            entscheiden(&lage(10_816, Some(10_400), Some(10_000)), &s),
            Entscheidung::Vorschlag(vec![Grund::UeberSchwelle { abweichung_bp: 816 }])
        );
        // Genau 5 % geht noch automatisch, auch nach unten.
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
        // Genau 20 % ist noch kein Sprung (aber über 5 % gegen die Referenz).
        assert_eq!(
            entscheiden(&lage(12_000, Some(10_000), Some(10_000)), &s),
            Entscheidung::Vorschlag(vec![Grund::UeberSchwelle {
                abweichung_bp: 2000
            }])
        );
        // +25 % und −21 % sind Sprünge.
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
        // Alter Preis 110,00 netto; Gestehung steigt auf 104 → Mindest 112,32.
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
