//! `ppc-lager`: Läger von PPCShop (ShopPlan Kap. 05 Schema `lager`, Kap. 38,
//! Kap. 47 G-04, Kap. 48 §3; Modulwoche 4, Mehrlager-Teile Woche 20).
//!
//! Reine Regeln (ohne Datenbank) in diesem Modul:
//!
//! * [`Lagerregel`]: je Artikel und Lager „Mindestlager“ (Mindestlagerstand,
//!   Zielbestand, Verpackungseinheit) oder „extern genügt“,
//! * [`verfuegbarkeit`]: was der Kunde sieht (K-07, Kap. 48 §3.2),
//! * [`nachbestellmenge`] und [`mindestlager_lage`]: der Nachbestellvorschlag
//!   (Kap. 48 §3.3).
//!
//! Die Abläufe mit Datenbank und Journal stehen in [`db`].
//!
//! Ein Distributor ist **kein Lager** (Kap. 42 §4): seine Meldungen zählen
//! nur als „lieferbar extern“, nie als eigener Bestand.

pub mod db;

use jiff::{SignedDuration, Timestamp};
use ppc_aufgabe::Prioritaet;
use ppc_preis::quelle::{self, Quelle};
use serde::{Deserialize, Serialize};

/// Spanne der Lieferanzeige „in x bis y Tagen“, bis die Lieferprognose
/// (Kap. 07, Woche 9) mit Historie und Feiertagen rechnet.
pub const LIEFERSPANNE_TAGE: u32 = 2;

/// Meldungen eines Lieferanten älter als 48 h zählen für die Anzeige nicht (A-25, K-07).
pub const MELDUNG_HOECHSTENS: SignedDuration = SignedDuration::from_hours(48);

/// Ab dieser Menge zeigt der Shop „mehr als 10“.
pub const ANZEIGE_HOECHSTENS: i64 = 10;

/// Lagerregel je Artikel und Lager (Kap. 48 §3.1).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "art", rename_all = "snake_case")]
pub enum Lagerregel {
    /// PPC hält den Artikel selbst vorrätig.
    Mindestlager {
        mindest: i32,
        ziel: i32,
        verpackungseinheit: i32,
    },
    /// Es genügt, wenn ein zugelassener Lieferant Bestand meldet.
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

/// Was der Kunde sieht (K-07).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "lage", rename_all = "snake_case")]
pub enum Verfuegbarkeit {
    /// Freier eigener Bestand > 0; `menge` ist der freie Bestand.
    AufLager { menge: i64 },
    /// Eigener Bestand 0, ein zugelassener Lieferant meldet Bestand.
    Lieferbar {
        von_tage: u32,
        bis_tage: u32,
        lieferant: String,
    },
    /// Eigener Bestand 0, kein Lieferant mit aktueller Meldung und Bestand.
    DerzeitNichtBestellbar,
    /// Gesperrt (Rückruf, Preisfreigabe ausstehend nach Frist, O-94).
    VoruebergehendNichtBestellbar { grund: String },
    /// Artikel nicht aktiv oder ohne Preis: nicht im Verkauf.
    NichtImVerkauf,
}

impl Verfuegbarkeit {
    pub fn bestellbar(&self) -> bool {
        matches!(self, Self::AufLager { .. } | Self::Lieferbar { .. })
    }

    /// Anzeigetext laut Kap. 48 §3.2.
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

/// K-07: Verfügbarkeit aus freiem eigenem Bestand, den Angeboten der
/// Lieferanten und einer Sperre (`None` = nicht gesperrt).
///
/// Ein Lieferant zählt, wenn er für den Artikel zugelassen und nicht
/// gesperrt ist, Bestand > 0 meldet und seine Meldung aktuell ist (nicht
/// älter als das doppelte Feed-Intervall und höchstens 48 h). Unter mehreren
/// gilt die Reihenfolge der Lieferantenwahl (Kap. 48 §4); seine Lieferzeit
/// ergibt die Anzeige.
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

/// Kap. 48 §3.3: Zielbestand − freier Bestand − offene Lieferantenbestellungen,
/// aufgerundet auf die Verpackungseinheit; nie negativ.
pub fn nachbestellmenge(ziel: i32, frei: i64, offen_bestellt: i64, verpackungseinheit: i32) -> i64 {
    let fehlt = i64::from(ziel) - frei.max(0) - offen_bestellt.max(0);
    if fehlt <= 0 {
        return 0;
    }
    let ve = i64::from(verpackungseinheit.max(1));
    (fehlt + ve - 1) / ve * ve
}

/// Ist ein offener Punkt „Mindestlager unterschritten“ nötig, und mit welcher
/// Priorität? Der Punkt entsteht, wenn der freie Bestand unter dem
/// Mindestlagerstand liegt und die offenen Bestellungen das nicht schon
/// decken (sonst würde jede Reservierung einen schon bestellten Punkt neu
/// öffnen). „Dringend“, wenn der freie Bestand 0 ist.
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
        // RF-29: alle Lieferanten melden 0 → derzeit nicht bestellbar.
        let v = verfuegbarkeit(0, &[q("ingram", 100, 0, 2, 30)], None, j);
        assert_eq!(v, Verfuegbarkeit::DerzeitNichtBestellbar);
        assert!(!v.bestellbar());
        // Meldung älter als 48 h zählt nicht, auch bei langem Intervall.
        let mut alt = q("ingram", 100, 5, 2, 49 * 60);
        alt.intervall = SignedDuration::from_hours(48);
        assert_eq!(
            verfuegbarkeit(0, &[alt], None, j),
            Verfuegbarkeit::DerzeitNichtBestellbar
        );
        // Gesperrt schlägt alles.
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
        // Ziel 20, frei 3, offen 0, VE 5 → 17 → 20.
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
