//! Die vier Admin-Stufen (ShopPlan Kap. 41 Abschnitt 4, O-82) und die Fristen
//! des Dienstes.
//!
//! | Stufe | Schutz |
//! |---|---|
//! | 1 | angemeldete Sitzung (Passkey), Leerlauf 30 min |
//! | 2 | wie 1, jede Änderung als ADMIN_AKTION im Journal |
//! | 3 | erneute Passkey-Bestätigung für genau diese Anfrage oder Freigabesitzung ≤ 15 min |
//! | 4 | Vorgang vom Server festgelegt, Bestätigung mit Hardware-Schlüssel am zweiten Gerät, Ausführung frühestens 24 h danach, dazu freigeschaltete Sitzung |

use jiff::SignedDuration;

/// Leerlauf einer Sitzung (Kap. 41: 30 min).
pub const LEERLAUF: SignedDuration = SignedDuration::from_mins(30);
/// Höchste Dauer einer Sitzung, auch bei Arbeit (Auslegung A-ADM-03: 12 h).
pub const SITZUNG_MAX: SignedDuration = SignedDuration::from_hours(12);
/// Freigabesitzung für Stufe 3 und 4 (Kap. 41: höchstens 15 min).
pub const FREIGABE: SignedDuration = SignedDuration::from_mins(15);
/// Gültigkeit einer WebAuthn-Challenge (Auslegung A-ADM-03: 5 min).
pub const CHALLENGE: SignedDuration = SignedDuration::from_mins(5);
/// Eine Einzelbestätigung (Stufe 3) ist so lange einlösbar (A-ADM-03: 5 min).
pub const EINZELBESTAETIGUNG: SignedDuration = SignedDuration::from_mins(5);
/// Wartezeit zwischen Bestätigung und Ausführung (Kap. 41: 24 h).
pub const WARTEZEIT: SignedDuration = SignedDuration::from_hours(24);
/// Ein Vorgang muss binnen 1 h am zweiten Gerät bestätigt werden (A-ADM-03).
pub const BESTAETIGEN_BIS: SignedDuration = SignedDuration::from_hours(1);
/// Nach der Wartezeit bleibt ein Vorgang 7 Tage ausführbar (A-ADM-03).
pub const AUSFUEHRBAR: SignedDuration = SignedDuration::from_hours(7 * 24);
/// Einrichtungscode für einen neuen Passkey (A-ADM-03: 24 h).
pub const EINRICHTUNG: SignedDuration = SignedDuration::from_hours(24);
/// Sperre nach Fehlversuchen: so viele in diesem Fenster (A-ADM-03: 5 in 15 min).
pub const FEHLVERSUCHE: i64 = 5;
pub const FEHLVERSUCHE_FENSTER: SignedDuration = SignedDuration::from_mins(15);

/// Admin-Stufe einer Aktion.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Stufe {
    Lesen = 1,
    Aendern = 2,
    Kritisch = 3,
    Hoechste = 4,
}

impl Stufe {
    pub fn zahl(self) -> i16 {
        self as i16
    }

    pub fn aus_zahl(z: i16) -> Option<Self> {
        Some(match z {
            1 => Self::Lesen,
            2 => Self::Aendern,
            3 => Self::Kritisch,
            4 => Self::Hoechste,
            _ => return None,
        })
    }
}

/// Aktionen der Stufe 4, die nur als Vorgang laufen (Kap. 41 §4: neue
/// Admin-Zugänge, Schlüssel). Weitere (Bankverbindung, Erstattung > 1.000 €,
/// Massenlöschung) kommen mit ihren Fachendpunkten (AP-6).
pub const VORGANG_AKTIONEN: &[&str] = &[
    "admin.konto_anlegen",
    "admin.passkey_hinzufuegen",
    "admin.konto_entsperren",
    "admin.stufe_aendern",
];

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn stufen_geordnet() {
        assert!(Stufe::Lesen < Stufe::Aendern && Stufe::Kritisch < Stufe::Hoechste);
        for z in 1..=4 {
            assert_eq!(Stufe::aus_zahl(z).map(Stufe::zahl), Some(z));
        }
        assert_eq!(Stufe::aus_zahl(0), None);
        assert_eq!(Stufe::aus_zahl(5), None);
        assert!(FREIGABE <= SignedDuration::from_mins(15));
        assert!(WARTEZEIT >= SignedDuration::from_hours(24));
    }
}
