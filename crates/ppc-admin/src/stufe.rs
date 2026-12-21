// Co-author: OpenAI Codex
//! The four admin levels (ShopPlan chapter 41 section 4, O-82) and the deadlines of the service.
//!
//! | Stufe | Schutz |
//! |---|---|
//! | 1 | angemeldete Sitzung (Passkey), Leerlauf 30 min |
//! | 2 | wie 1, jede Änderung als ADMIN_AKTION im Journal |
//! | 3 | erneute Passkey-Bestätigung für genau diese Anfrage oder Freigabesitzung ≤ 15 min |
//! | 4 | Vorgang vom Server festgelegt, Bestätigung mit Hardware-Schlüssel am zweiten Gerät, Ausführung frühestens 24 h danach, dazu freigeschaltete Sitzung |

use jiff::SignedDuration;

/// Optional ShopLab idle timeout for an explicitly trusted browser.
pub const TRUSTED_IDLE: SignedDuration = SignedDuration::from_hours(2);
pub const LEERLAUF: SignedDuration = SignedDuration::from_mins(30);
/// Maximum duration of a meeting, even at work (interpretation A-ADM-03: 12 h).
pub const SITZUNG_MAX: SignedDuration = SignedDuration::from_hours(12);
/// Release meeting for levels 3 and 4 (Ch. 41: not more than 15 min).
pub const FREIGABE: SignedDuration = SignedDuration::from_mins(15);
/// Validity of a WebAuthn Challenge (design A-ADM-03: 5 min).
pub const CHALLENGE: SignedDuration = SignedDuration::from_mins(5);
/// A single confirmation (level 3) is redeemable for so long (A-ADM-03: 5 min).
pub const EINZELBESTAETIGUNG: SignedDuration = SignedDuration::from_mins(5);
/// Waiting period between confirmation and execution (Ch. 41: 24 h).
pub const WARTEZEIT: SignedDuration = SignedDuration::from_hours(24);
/// A process must be confirmed within 1 h on the second device (A-ADM-03).
pub const BESTAETIGEN_BIS: SignedDuration = SignedDuration::from_hours(1);
/// After waiting time, a process remains executable for 7 days (A-ADM-03).
pub const AUSFUEHRBAR: SignedDuration = SignedDuration::from_hours(7 * 24);
/// Configuration code for a new passkey (A-ADM-03: 24 h).
pub const EINRICHTUNG: SignedDuration = SignedDuration::from_hours(24);
// Co-author: OpenAI Codex. Login lockouts are enforced by migration 0011.

/// Admin level of an action.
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

/// Step 4 actions which are only in operation (Ch. 41 §4: new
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
