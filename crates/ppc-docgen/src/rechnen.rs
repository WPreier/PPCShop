//! Eigene Rechenprüfung (Kap. 40): Positionsbeträge, Steuer je Satz, Summen.
//!
//! Regeln (gleich für PDF und alle XML-Ausgaben, damit EN 16931 BR-CO-10,
//! BR-CO-13, BR-CO-15, BR-S-08 und BR-CO-17 halten):
//!
//! * Positionsbetrag = Menge × Einzelpreis, kaufmännisch auf Cent gerundet,
//!   minus Positionsrabatt.
//! * Steuer **je Kategorie und Satz** auf die Summe der Positionsbeträge, auf
//!   Cent gerundet (nicht je Position; so verlangt es EN 16931).
//! * Brutto = Netto + Steuer. Zahlbar = Brutto − schon bezahlt.
//! * Kaufmännisch runden: ab einem halben Cent weg von null.

use std::collections::BTreeMap;

use jiff::civil::Date;
use serde::Serialize;

use crate::modell::{Art, Beleg, Steuer};

/// Rundet `zaehler / nenner` kaufmännisch (halb weg von null). `nenner > 0`.
pub fn runden(zaehler: i128, nenner: i128) -> i64 {
    let halb = nenner / 2;
    let q = if zaehler >= 0 {
        (zaehler + halb) / nenner
    } else {
        (zaehler - halb) / nenner
    };
    i64::try_from(q).unwrap_or(if q > 0 { i64::MAX } else { i64::MIN })
}

/// Eine gerechnete Position.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Zeile {
    pub nr: u32,
    /// Menge × Einzelpreis, gerundet.
    pub grund: i64,
    pub rabatt: i64,
    /// Positionsbetrag netto (BT-131).
    pub betrag: i64,
    pub steuer: Steuer,
}

/// Summe je Steuerkategorie und Satz (BG-23).
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct SteuerSumme {
    pub steuer: Steuer,
    /// Bemessungsgrundlage (BT-116).
    pub basis: i64,
    /// Steuerbetrag (BT-117).
    pub betrag: i64,
}

/// Skonto bei Zahlung bis zum Datum.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct SkontoBetrag {
    pub bis: Date,
    pub prozent: u32,
    pub betrag: i64,
    /// Zahlbar mit Skonto.
    pub zahlbar: i64,
}

/// Alle Summen eines Belegs.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Summen {
    pub zeilen: Vec<Zeile>,
    pub steuern: Vec<SteuerSumme>,
    /// Summe der Positionsbeträge (BT-106 = BT-109, keine Belegrabatte).
    pub netto: i64,
    /// Summe der Steuer (BT-110).
    pub steuer: i64,
    /// BT-112.
    pub brutto: i64,
    /// BT-113.
    pub bezahlt: i64,
    /// BT-115; bei der Mahnung offene Posten + Spesen + Zinsen.
    pub zahlbar: i64,
    pub skonto: Option<SkontoBetrag>,
}

/// Rechenfehler: Beträge außerhalb des Bereichs.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Ueberlauf;

/// Rechnet einen Beleg.
pub fn rechnen(b: &Beleg) -> Result<Summen, Ueberlauf> {
    let mut zeilen = Vec::with_capacity(b.positionen.len());
    let mut je_satz: BTreeMap<Steuer, i64> = BTreeMap::new();
    for p in &b.positionen {
        let grund = runden(i128::from(p.menge) * i128::from(p.einzelpreis), 1000);
        let betrag = grund.checked_sub(p.rabatt).ok_or(Ueberlauf)?;
        let s = je_satz.entry(p.steuer).or_default();
        *s = s.checked_add(betrag).ok_or(Ueberlauf)?;
        zeilen.push(Zeile {
            nr: p.nr,
            grund,
            rabatt: p.rabatt,
            betrag,
            steuer: p.steuer,
        });
    }
    let steuern: Vec<SteuerSumme> = je_satz
        .into_iter()
        .map(|(steuer, basis)| SteuerSumme {
            steuer,
            basis,
            betrag: runden(i128::from(basis) * i128::from(steuer.satz), 10_000),
        })
        .collect();
    let netto = summe(zeilen.iter().map(|z| z.betrag))?;
    let steuer = summe(steuern.iter().map(|s| s.betrag))?;
    let brutto = netto.checked_add(steuer).ok_or(Ueberlauf)?;
    let bezahlt = b.zahlung.as_ref().map_or(0, |z| z.bezahlt);
    let zahlbar = match (&b.art, &b.mahnung) {
        (Art::Mahnung, Some(m)) => {
            summe(m.posten.iter().map(|p| p.offen).chain([m.spesen, m.zinsen]))?
        }
        _ => brutto.checked_sub(bezahlt).ok_or(Ueberlauf)?,
    };
    let skonto = b
        .zahlung
        .as_ref()
        .and_then(|z| z.skonto)
        .filter(|_| {
            matches!(
                b.art,
                Art::Rechnung | Art::Auftragsbestaetigung | Art::Angebot
            )
        })
        .map(|s| {
            let betrag = runden(i128::from(zahlbar) * i128::from(s.prozent), 10_000);
            SkontoBetrag {
                bis: s.bis,
                prozent: s.prozent,
                betrag,
                zahlbar: zahlbar - betrag,
            }
        });
    Ok(Summen {
        zeilen,
        steuern,
        netto,
        steuer,
        brutto,
        bezahlt,
        zahlbar,
        skonto,
    })
}

fn summe(mut i: impl Iterator<Item = i64>) -> Result<i64, Ueberlauf> {
    i.try_fold(0i64, |a, x| a.checked_add(x)).ok_or(Ueberlauf)
}

/// Cent als Dezimalzahl mit Punkt: `123456` → `1234.56` (für XML).
pub fn dezimal(cent: i64) -> String {
    let v = if cent < 0 { "-" } else { "" };
    let a = cent.unsigned_abs();
    format!("{v}{}.{:02}", a / 100, a % 100)
}

/// Tausendstel als Dezimalzahl: `1500` → `1.500`.
pub fn menge(tausendstel: i64) -> String {
    let v = if tausendstel < 0 { "-" } else { "" };
    let a = tausendstel.unsigned_abs();
    format!("{v}{}.{:03}", a / 1000, a % 1000)
}

/// Hundertstel Prozent als Dezimalzahl: `2000` → `20.00`.
pub fn prozent(hundertstel: u32) -> String {
    format!("{}.{:02}", hundertstel / 100, hundertstel % 100)
}

/// Cent für den Beleg: `123456` → `1.234,56` (deutsche Schreibweise).
pub fn euro(cent: i64) -> String {
    let v = if cent < 0 { "−" } else { "" };
    let a = cent.unsigned_abs();
    let ganz = (a / 100).to_string();
    let mut gruppiert = String::new();
    for (i, c) in ganz.chars().enumerate() {
        if i > 0 && (ganz.len() - i).is_multiple_of(3) {
            gruppiert.push('.');
        }
        gruppiert.push(c);
    }
    format!("{v}{gruppiert},{:02}", a % 100)
}

/// Menge für den Beleg: `1000` → `1`, `1500` → `1,5`.
pub fn menge_text(tausendstel: i64) -> String {
    let s = menge(tausendstel);
    let s = s.trim_end_matches('0').trim_end_matches('.');
    s.replace('.', ",")
}

/// Prozent für den Beleg: `2000` → `20`, `250` → `2,5`.
pub fn prozent_text(hundertstel: u32) -> String {
    let s = prozent(hundertstel);
    s.trim_end_matches('0')
        .trim_end_matches('.')
        .replace('.', ",")
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used)]
    use super::*;

    #[test]
    fn runden_kaufmaennisch() {
        assert_eq!(runden(5, 10), 1);
        assert_eq!(runden(4, 10), 0);
        assert_eq!(runden(-5, 10), -1);
        assert_eq!(runden(-4, 10), 0);
        assert_eq!(runden(12345, 100), 123);
        assert_eq!(runden(12350, 100), 124);
    }

    #[test]
    fn texte() {
        assert_eq!(dezimal(123456), "1234.56");
        assert_eq!(dezimal(-5), "-0.05");
        assert_eq!(euro(123456789), "1.234.567,89");
        assert_eq!(euro(99), "0,99");
        assert_eq!(euro(100000), "1.000,00");
        assert_eq!(menge_text(1000), "1");
        assert_eq!(menge_text(1500), "1,5");
        assert_eq!(menge_text(250), "0,25");
        assert_eq!(prozent_text(2000), "20");
        assert_eq!(prozent_text(250), "2,5");
        assert_eq!(prozent(1000), "10.00");
    }
}
