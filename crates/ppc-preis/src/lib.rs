//! `ppc-preis`: die Preisrechnung von PPCShop (ShopPlan Kap. 07, 35, 42, 47, 48).
//!
//! Alles ist ganzzahlig (Kap. 40, kein Gleitkomma bei Geld):
//!
//! * [`Betrag`]: Zehntausendstel Euro (4 Nachkommastellen), so genau wie die
//!   Preislisten der Distributoren; Einkauf und Kalkulation,
//! * [`Cent`]: Verkaufspreise, Rechnungen, Anzeige,
//! * [`Bp`]: Prozentsätze in Basispunkten (1 bp = 0,01 %).
//!
//! Module:
//!
//! * [`kalkulation`]: effektiver EK → Gestehungspreis → Listenpreis mit
//!   Aufschlag, Produkt- und Gruppenrabatt, Mindestaufschlag und Rundung,
//! * [`kondition`]: Endpreis an der Kasse in der festen Reihenfolge
//!   Staffel/Produkt → Kunde → Aktion → Zahlart; Mindestaufschlag vor dem
//!   Zahlart-Rabatt; Streichpreis nur mit 30-Tage-Tiefstpreis (§ 9a PrAG),
//! * [`schutz`]: automatische Veröffentlichung nur innerhalb von ±5 % gegen
//!   den zuletzt manuell freigegebenen Referenzpreis (A-25, A-26, O-94),
//! * [`quelle`]: Lieferantenwahl nach Kategorie, Termin und Preis (Kap. 48 §4.2, O-99).

pub mod kalkulation;
pub mod kondition;
pub mod quelle;
pub mod schutz;

use serde::{Deserialize, Serialize};

/// Geldbetrag in Zehntausendstel Euro (1 € = 10 000).
#[derive(
    Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Default, Serialize, Deserialize,
)]
pub struct Betrag(pub i64);

/// Geldbetrag in Cent.
#[derive(
    Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Default, Serialize, Deserialize,
)]
pub struct Cent(pub i64);

/// Prozentsatz in Basispunkten: 100 % = 10 000.
#[derive(
    Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Default, Serialize, Deserialize,
)]
pub struct Bp(pub i64);

/// Umsatzsteuer Normalsatz Österreich (20 %).
pub const UST_AT: Bp = Bp(2000);

/// Ganzzahlige Division mit kaufmännischer Rundung (halbe Einheit weg von null).
pub(crate) fn div_runden(z: i128, n: i128) -> i128 {
    debug_assert!(n > 0);
    if z >= 0 {
        (z + n / 2) / n
    } else {
        -((-z + n / 2) / n)
    }
}

/// Ganzzahlige Division, aufgerundet (nur für nicht negative Werte genutzt).
pub(crate) fn div_auf(z: i128, n: i128) -> i128 {
    debug_assert!(n > 0);
    if z >= 0 { (z + n - 1) / n } else { z / n }
}

impl Betrag {
    pub const NULL: Betrag = Betrag(0);

    /// `x × (1 + p)`, kaufmännisch gerundet.
    pub fn plus_prozent(self, p: Bp) -> Betrag {
        Betrag(div_runden(i128::from(self.0) * i128::from(10_000 + p.0), 10_000) as i64)
    }

    /// `x × (1 − p)`, kaufmännisch gerundet.
    pub fn minus_prozent(self, p: Bp) -> Betrag {
        Betrag(div_runden(i128::from(self.0) * i128::from(10_000 - p.0), 10_000) as i64)
    }

    /// Auf ganze Cent, kaufmännisch.
    pub fn cent(self) -> Cent {
        Cent(div_runden(i128::from(self.0), 100) as i64)
    }

    /// Auf ganze Cent, aufgerundet.
    pub fn cent_auf(self) -> Cent {
        Cent(div_auf(i128::from(self.0), 100) as i64)
    }

    /// Liest `12,3456`, `12.3456`, `1.234,50` (mit `dezimal = ','`) oder
    /// `1,234.50` (mit `dezimal = '.'`). Höchstens 4 Nachkommastellen,
    /// keine Exponenten, kein Vorzeichen außer `-`.
    pub fn lesen(text: &str, dezimal: char) -> Result<Betrag, String> {
        let t = text.trim();
        let tausender = if dezimal == ',' { '.' } else { ',' };
        let (neg, t) = match t.strip_prefix('-') {
            Some(r) => (true, r),
            None => (false, t),
        };
        let ohne: String = t.chars().filter(|c| *c != tausender).collect();
        let (ganz, teil) = match ohne.split_once(dezimal) {
            Some((g, b)) => (g, b),
            None => (ohne.as_str(), ""),
        };
        if ganz.is_empty()
            || ganz.len() > 12
            || teil.len() > 4
            || !ganz.bytes().all(|b| b.is_ascii_digit())
            || !teil.bytes().all(|b| b.is_ascii_digit())
        {
            return Err(format!("kein Betrag: {text:?}"));
        }
        let g: i64 = ganz.parse().map_err(|_| format!("kein Betrag: {text:?}"))?;
        let b: i64 = if teil.is_empty() {
            0
        } else {
            format!("{teil:0<4}")
                .parse()
                .map_err(|_| format!("kein Betrag: {text:?}"))?
        };
        let v = g * 10_000 + b;
        Ok(Betrag(if neg { -v } else { v }))
    }
}

impl Cent {
    /// In Zehntausendstel Euro.
    pub fn betrag(self) -> Betrag {
        Betrag(self.0 * 100)
    }

    /// `x × (1 − p)`, kaufmännisch auf Cent.
    pub fn minus_prozent(self, p: Bp) -> Cent {
        Cent(div_runden(i128::from(self.0) * i128::from(10_000 - p.0), 10_000) as i64)
    }

    /// `x × (1 + p)`, kaufmännisch auf Cent.
    pub fn plus_prozent(self, p: Bp) -> Cent {
        Cent(div_runden(i128::from(self.0) * i128::from(10_000 + p.0), 10_000) as i64)
    }
}

impl std::fmt::Display for Cent {
    /// `1.234,50 €` (österreichische Schreibweise).
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let neg = self.0 < 0;
        let a = self.0.unsigned_abs();
        let euro = (a / 100).to_string();
        let mut gruppiert = String::new();
        for (i, z) in euro.chars().enumerate() {
            if i > 0 && (euro.len() - i).is_multiple_of(3) {
                gruppiert.push('.');
            }
            gruppiert.push(z);
        }
        write!(
            f,
            "{}{gruppiert},{:02} €",
            if neg { "-" } else { "" },
            a % 100
        )
    }
}

impl Bp {
    /// Relative Abweichung `(neu − alt) / alt` in Basispunkten, gerundet.
    /// `None`, wenn `alt` nicht positiv ist.
    pub fn abweichung(alt: i64, neu: i64) -> Option<Bp> {
        (alt > 0).then(|| Bp(div_runden(i128::from(neu - alt) * 10_000, i128::from(alt)) as i64))
    }

    /// Liest `20`, `20,5`, `20.25` (Prozent) in Basispunkte.
    pub fn lesen_prozent(text: &str) -> Result<Bp, String> {
        let t = text.trim().replace(',', ".");
        let b = Betrag::lesen(&t, '.')?;
        if b.0 % 100 != 0 {
            return Err(format!("höchstens zwei Nachkommastellen: {text:?}"));
        }
        Ok(Bp(b.0 / 100))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn betrag_lesen() {
        assert_eq!(Betrag::lesen("12,3456", ',').unwrap(), Betrag(123_456));
        assert_eq!(Betrag::lesen("12.5", '.').unwrap(), Betrag(125_000));
        assert_eq!(Betrag::lesen("1.234,50", ',').unwrap(), Betrag(12_345_000));
        assert_eq!(Betrag::lesen("1,234.50", '.').unwrap(), Betrag(12_345_000));
        assert_eq!(Betrag::lesen(" 7 ", ',').unwrap(), Betrag(70_000));
        assert_eq!(Betrag::lesen("-0,5", ',').unwrap(), Betrag(-5_000));
        for falsch in ["", ",5", "1,23456", "1e3", "12a", "+1", "NaN", "1 000"] {
            assert!(Betrag::lesen(falsch, ',').is_err(), "{falsch}");
        }
    }

    #[test]
    fn rundung_und_anzeige() {
        assert_eq!(Betrag(12_345).cent(), Cent(123));
        assert_eq!(Betrag(12_350).cent(), Cent(124));
        assert_eq!(Betrag(12_301).cent_auf(), Cent(124));
        assert_eq!(Cent(123_450).to_string(), "1.234,50 €");
        assert_eq!(Cent(990).to_string(), "9,90 €");
        assert_eq!(Cent(-5).to_string(), "-0,05 €");
        assert_eq!(Cent(100_000_000).to_string(), "1.000.000,00 €");
    }

    #[test]
    fn prozent() {
        assert_eq!(Bp::abweichung(10_000, 10_500), Some(Bp(500)));
        assert_eq!(Bp::abweichung(10_000, 9_400), Some(Bp(-600)));
        assert_eq!(Bp::abweichung(0, 1), None);
        assert_eq!(Bp::lesen_prozent("20").unwrap(), Bp(2000));
        assert_eq!(Bp::lesen_prozent("2,5").unwrap(), Bp(250));
        assert!(Bp::lesen_prozent("2,555").is_err());
        assert_eq!(Betrag(1_000_000).plus_prozent(Bp(2000)), Betrag(1_200_000));
        assert_eq!(Cent(1000).minus_prozent(Bp(333)), Cent(967));
    }
}
