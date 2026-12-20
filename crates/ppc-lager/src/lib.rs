// Co-author: OpenAI Codex
//! `ppc-lager`: PPCShop (ShopPlan, chap. 05) `lager`, chap. 38, chap. 47 G-04, chap. 48 §3; module
//! week 4, multi-camp parts week 20).
//!
//! Pure rules (without database) in this module:
//!
//! * [`Lagerregel`]: per item and camp "Minimum stock" (minimum stock level,
//!   The Commission has also proposed that the measures be implemented in the light of the above.
//! * [`verfuegbarkeit`]: what the customer sees (K-07, chap. 48 §3.2),
//! * [`nachbestellmenge`] and [`mindestlager_lage`]: the reorder proposal
//!   (Kap. 48 §3.3).
//!
//! The processes with database and journal are listed in [`db`].
//!
//! A distributor is **no storage** (Ch. 42 §4): His messages count only as "available externally",
//! never as his own inventory.

pub mod db;

use jiff::{SignedDuration, Timestamp};
use ppc_aufgabe::Prioritaet;
use ppc_preis::quelle::{self, Quelle};
use serde::{Deserialize, Serialize};

/// Range of the delivery display "in x to y days" until the delivery forecast (Ch. 07, week 9)
/// expects history and holidays.
pub const LIEFERSPANNE_TAGE: u32 = 2;

/// Notifications from a supplier older than 48 h do not count for the display (A-25, K-07).
pub const MELDUNG_HOECHSTENS: SignedDuration = SignedDuration::from_hours(48);

/// From this amount the shop shows "more than 10".
pub const ANZEIGE_HOECHSTENS: i64 = 10;

/// Stock rules per item and stock (Ch. 48 §3.1).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "art", rename_all = "snake_case")]
pub enum Lagerregel {
    /// PPC keeps the article in stock itself.
    Mindestlager {
        mindest: i32,
        ziel: i32,
        verpackungseinheit: i32,
    },
    /// It is sufficient for an approved supplier to report inventory.
    ExternGenuegt,
}

impl Lagerregel {
    pub fn pruefen(&self) -> Result<(), String> {
        match *self {
            Lagerregel::Mindestlager {
                mindest,
                ziel,
                verpackungseinheit,
            } => {
                if mindest < 1 {
                    Err("Mindestlagerstand muss mindestens 1 sein".into())
                } else if ziel < mindest {
                    Err("Zielbestand muss mindestens so groß wie der Mindestlagerstand sein".into())
                } else if verpackungseinheit < 1 {
                    Err("Verpackungseinheit muss mindestens 1 sein".into())
                } else {
                    Ok(())
                }
            }
            Lagerregel::ExternGenuegt => Ok(()),
        }
    }

    pub fn art(&self) -> &'static str {
        match self {
            Lagerregel::Mindestlager { .. } => "mindestlager",
            Lagerregel::ExternGenuegt => "extern_genuegt",
        }
    }
}

/// What the customer sees (K-07).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "lage", rename_all = "snake_case")]
pub enum Verfuegbarkeit {
    /// Freier eigener Bestand > 0; `menge` ist der freie Bestand.
    AufLager { menge: i64 },
    /// Own inventory 0, an approved supplier reports inventory.
    Lieferbar {
        von_tage: u32,
        bis_tage: u32,
        lieferant: String,
    },
    /// Own inventory 0, no supplier with current notification and inventory.
    DerzeitNichtBestellbar,
    /// Locked (recall, price release pending by deadline, O-94).
    VoruebergehendNichtBestellbar { grund: String },
    /// Items not active or without price: not in sale.
    NichtImVerkauf,
}

impl Verfuegbarkeit {
    pub fn bestellbar(&self) -> bool {
        matches!(self, Self::AufLager { .. } | Self::Lieferbar { .. })
    }

    /// Display text according to chapter 48 §3.2.
    pub fn text(&self) -> String {
        match self {
            Self::AufLager { menge } if *menge > ANZEIGE_HOECHSTENS => {
                "Auf Lager (mehr als 10)".into()
            }
            Self::AufLager { menge } => format!("Auf Lager ({menge} Stück)"),
            Self::Lieferbar {
                von_tage, bis_tage, ..
            } => format!("Lieferbar in {von_tage} bis {bis_tage} Tagen"),
            Self::DerzeitNichtBestellbar => "Derzeit nicht bestellbar".into(),
            Self::VoruebergehendNichtBestellbar { .. } => "Vorübergehend nicht bestellbar".into(),
            Self::NichtImVerkauf => "Nicht im Verkauf".into(),
        }
    }
}

/// K-07: Availability from free own inventory, supplier offers and a barrier (`None` = not locked).
///
/// A supplier counts when he approves the item and does not
/// gesperrt ist, Bestand > 0 meldet und seine Meldung aktuell ist (nicht
/// over the double feed interval and not more than 48 h). Among several, the order of supplier
/// choice (Ch. 48 §4) applies; its delivery time results in the display.
pub fn verfuegbarkeit(
    frei_eigen: i64,
    quellen: &[Quelle],
    sperre: Option<&str>,
    jetzt: Timestamp,
) -> Verfuegbarkeit {
    if let Some(g) = sperre {
        return Verfuegbarkeit::VoruebergehendNichtBestellbar { grund: g.into() };
    }
    if frei_eigen > 0 {
        return Verfuegbarkeit::AufLager { menge: frei_eigen };
    }
    let mit_bestand: Vec<Quelle> = quellen
        .iter()
        .filter(|q| {
            q.bestand > 0
                && jetzt.duration_since(q.stand) <= MELDUNG_HOECHSTENS
                && q.kandidat(jetzt)
        })
        .cloned()
        .collect();
    match quelle::waehlen(&mit_bestand, jetzt, None) {
        Some(q) => Verfuegbarkeit::Lieferbar {
            von_tage: q.liefertage,
            bis_tage: q.liefertage + LIEFERSPANNE_TAGE,
            lieferant: q.lieferant.clone(),
        },
        None => Verfuegbarkeit::DerzeitNichtBestellbar,
    }
}

/// Chapter 48 §3.3: Target population − free inventory − open supplier orders, rounded up to the
/// packaging unit; never negative.
pub fn nachbestellmenge(ziel: i32, frei: i64, offen_bestellt: i64, verpackungseinheit: i32) -> i64 {
    let fehlt = i64::from(ziel) - frei.max(0) - offen_bestellt.max(0);
    if fehlt <= 0 {
        return 0;
    }
    let ve = i64::from(verpackungseinheit.max(1));
    (fehlt + ve - 1) / ve * ve
}

/// Is an open point "Minimum Camps Less" necessary, and with what priority? The point arises if the
/// free stock is below the minimum stock level and the open orders do not cover it already
/// (otherwise, any reservation would reopen a already ordered point). "Urgent if the free stock is
/// 0.
pub fn mindestlager_lage(regel: &Lagerregel, frei: i64, offen_bestellt: i64) -> Option<Prioritaet> {
    match *regel {
        Lagerregel::Mindestlager { mindest, .. }
            if frei < i64::from(mindest) && frei + offen_bestellt < i64::from(mindest) =>
        {
            Some(if frei <= 0 {
                Prioritaet::Dringend
            } else {
                Prioritaet::Normal
            })
        }
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use ppc_preis::Betrag;

    fn jetzt() -> Timestamp {
        "2027-02-01T10:00:00Z".parse().unwrap()
    }

    fn q(name: &str, kategorie: u16, bestand: i64, tage: u32, alter_min: i64) -> Quelle {
        Quelle {
            lieferant: name.into(),
            kategorie,
            gesperrt: false,
            zuordnung_bestaetigt: true,
            stand: jetzt() - SignedDuration::from_mins(alter_min),
            intervall: SignedDuration::from_hours(24),
            bestand,
            lieferzeit_bestaetigt: false,
            liefertage: tage,
            effektiver_ek: Betrag(10_0000),
            abgelehnt: false,
        }
    }

    #[test]
    fn k_07_tabelle() {
        let j = jetzt();
        assert_eq!(
            verfuegbarkeit(3, &[], None, j).text(),
            "Auf Lager (3 Stück)"
        );
        assert_eq!(
            verfuegbarkeit(11, &[], None, j).text(),
            "Auf Lager (mehr als 10)"
        );
        let v = verfuegbarkeit(0, &[q("ingram", 100, 5, 2, 30)], None, j);
        assert_eq!(v.text(), "Lieferbar in 2 bis 4 Tagen");
        assert!(v.bestellbar());
        // RF-29: all suppliers report 0 → currently not available.
        let v = verfuegbarkeit(0, &[q("ingram", 100, 0, 2, 30)], None, j);
        assert_eq!(v, Verfuegbarkeit::DerzeitNichtBestellbar);
        assert!(!v.bestellbar());
        // Message older than 48 h does not count, even at a long interval.
        let mut alt = q("ingram", 100, 5, 2, 49 * 60);
        alt.intervall = SignedDuration::from_hours(48);
        assert_eq!(
            verfuegbarkeit(0, &[alt], None, j),
            Verfuegbarkeit::DerzeitNichtBestellbar
        );
        // Locked, everything beats.
        let v = verfuegbarkeit(5, &[], Some("mindestaufschlag"), j);
        assert_eq!(v.text(), "Vorübergehend nicht bestellbar");
    }

    #[test]
    fn lieferant_nach_kategorie_vor_lieferzeit() {
        let v = verfuegbarkeit(
            0,
            &[q("schnell", 200, 5, 1, 10), q("bevorzugt", 100, 5, 3, 10)],
            None,
            jetzt(),
        );
        assert_eq!(
            v,
            Verfuegbarkeit::Lieferbar {
                von_tage: 3,
                bis_tage: 5,
                lieferant: "bevorzugt".into()
            }
        );
    }

    #[test]
    fn nachbestellvorschlag() {
        // Objective 20, free 3, open 0, VE 5 → 17 → 20.
        assert_eq!(nachbestellmenge(20, 3, 0, 5), 20);
        assert_eq!(nachbestellmenge(20, 3, 10, 5), 10);
        assert_eq!(nachbestellmenge(20, 25, 0, 5), 0);
        assert_eq!(nachbestellmenge(10, -2, 0, 1), 10);
        let r = Lagerregel::Mindestlager {
            mindest: 5,
            ziel: 20,
            verpackungseinheit: 5,
        };
        assert_eq!(mindestlager_lage(&r, 5, 0), None);
        assert_eq!(mindestlager_lage(&r, 4, 0), Some(Prioritaet::Normal));
        assert_eq!(mindestlager_lage(&r, 0, 0), Some(Prioritaet::Dringend));
        assert_eq!(mindestlager_lage(&r, 2, 10), None, "schon bestellt");
        assert_eq!(mindestlager_lage(&Lagerregel::ExternGenuegt, 0, 0), None);
    }

    #[test]
    fn regel_pruefen() {
        assert!(
            Lagerregel::Mindestlager {
                mindest: 0,
                ziel: 5,
                verpackungseinheit: 1
            }
            .pruefen()
            .is_err()
        );
        assert!(
            Lagerregel::Mindestlager {
                mindest: 5,
                ziel: 4,
                verpackungseinheit: 1
            }
            .pruefen()
            .is_err()
        );
        assert!(
            Lagerregel::Mindestlager {
                mindest: 1,
                ziel: 1,
                verpackungseinheit: 0
            }
            .pruefen()
            .is_err()
        );
        assert!(Lagerregel::ExternGenuegt.pruefen().is_ok());
    }
}
