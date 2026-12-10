//! Lieferantenwahl (ShopPlan Kap. 48 §4.2, ersetzt Kap. 42 §4; O-99).
//!
//! 1. Kandidaten: zugelassene Lieferanten (Zuordnung bestätigt, nicht
//!    gesperrt) mit Lagerstand > 0 oder bestätigter Lieferzeit, aktueller
//!    Meldung (nicht älter als das Doppelte des Feed-Intervalls) und ohne
//!    Ablehnung dieser Zeile.
//! 2. Nur die beste vorhandene Kategorie (kleinste Rangzahl).
//! 3. Darin: wer den zugesagten Termin hält, mit dem niedrigsten effektiven
//!    EK; hält keiner den Termin, der schnellste.
//! 4. Bleibt in der Kategorie keiner, die nächstschlechtere.
//!
//! Die Kalkulation rechnet mit dem Lieferanten, den diese Regel **heute**
//! wählen würde (ohne Termin: der günstigste der besten Kategorie).

use jiff::{SignedDuration, Timestamp};
use serde::{Deserialize, Serialize};

use crate::Betrag;

/// Rangzahlen der drei Grundkategorien; weitere lassen sich dazwischen einfügen.
pub const BEVORZUGT: u16 = 100;
pub const NUR_WENN_NOETIG: u16 = 200;
pub const VERMEIDEN: u16 = 300;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Quelle {
    pub lieferant: String,
    /// Rang der Kategorie (je Artikel abweichend möglich); kleiner = besser.
    pub kategorie: u16,
    pub gesperrt: bool,
    pub zuordnung_bestaetigt: bool,
    /// Zeitpunkt der letzten Meldung (Feed-Lauf).
    pub stand: Timestamp,
    /// Feed-Intervall; veraltet nach dem Doppelten (Kap. 07).
    pub intervall: SignedDuration,
    pub bestand: i64,
    /// Lieferzeit vom Lieferanten bestätigt, auch ohne Lagerstand.
    pub lieferzeit_bestaetigt: bool,
    pub liefertage: u32,
    pub effektiver_ek: Betrag,
    /// Hat diese Auftragszeile schon abgelehnt.
    pub abgelehnt: bool,
}

impl Quelle {
    /// Meldung jünger als das doppelte Intervall?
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

/// Wählt den Lieferanten. `zugesagt_tage`: zugesagter Liefertermin in
/// Tagen ab heute; `None` für die Kalkulation (dann der günstigste).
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
        // Keiner hält den Termin: der schnellste, bei Gleichstand der günstigere.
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

/// Status des Angebots eines Lieferanten für die Anzeige (A-25 ZU).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Meldung {
    Aktuell,
    /// Älter als das doppelte Intervall: zählt nicht mehr (IMP-03).
    Veraltet,
    /// Älter als 48 h: „Verfügbarkeit wird geprüft“.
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
        // Kalkulation: günstigster der besten Kategorie (O-99).
        assert_eq!(waehlen(&v, jetzt(), None).unwrap().lieferant, "bevorzugt");
        // Termin 2 Tage: nur bevorzugt-teuer hält ihn.
        assert_eq!(
            waehlen(&v, jetzt(), Some(2)).unwrap().lieferant,
            "bevorzugt-teuer"
        );
        // Termin 1 Tag: keiner der Kategorie hält ihn → der schnellste darin.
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
