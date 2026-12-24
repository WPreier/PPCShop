// Co-author: OpenAI Codex
//! Clock for all services of PPCShop.
//!
//! ShopPlan ADR-16: Test clock and test doubles are part of the architecture, otherwise deadlines
//! (return, reminder stages, contract terms ...) are not verifiable. Each job that needs "now" gets
//! a [`Uhr`] and never calls himself `Timestamp::now()` The
//!
//! Die [`TestUhr`] runs like the simulators in ShopTest only **forward**.

pub mod kalender;

use std::sync::Mutex;

use jiff::{SignedDuration, Timestamp};

/// Source of current time (UTC, cut to microseconds like PostgreSQL).
pub trait Uhr: Send + Sync {
    fn jetzt(&self) -> Timestamp;
}

/// Real time of the server (NTS synchronized via chrony).
#[derive(Debug, Default, Clone, Copy)]
pub struct SystemUhr;

impl Uhr for SystemUhr {
    fn jetzt(&self) -> Timestamp {
        auf_mikrosekunden(Timestamp::now())
    }
}

/// Fixed watch for tests, only adjustable forward.
#[derive(Debug)]
pub struct TestUhr {
    zeit: Mutex<Timestamp>,
}

/// Error adjusting the test clock.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Rueckwaerts {
    pub jetzt: Timestamp,
    pub verlangt: Option<Timestamp>,
}

impl std::fmt::Display for Rueckwaerts {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self.verlangt {
            Some(v) => write!(
                f,
                "Testuhr läuft nur vorwärts: jetzt {}, verlangt {v}",
                self.jetzt
            ),
            None => write!(f, "Testuhr: Zeitpunkt außerhalb des gültigen Bereichs"),
        }
    }
}

impl std::error::Error for Rueckwaerts {}

impl TestUhr {
    pub fn neu(start: Timestamp) -> Self {
        Self {
            zeit: Mutex::new(auf_mikrosekunden(start)),
        }
    }

    /// Turn the clock around `dauer` The Negative duration is rejected.
    pub fn vorstellen(&self, dauer: SignedDuration) -> Result<Timestamp, Rueckwaerts> {
        let jetzt = self.jetzt();
        let neu = jetzt.checked_add(dauer).map_err(|_| Rueckwaerts {
            jetzt,
            verlangt: None,
        })?;
        self.setzen(neu)
    }

    /// Set the clock to a time that is not before the current one.
    pub fn setzen(&self, zeit: Timestamp) -> Result<Timestamp, Rueckwaerts> {
        let mut z = self.zeit.lock().unwrap_or_else(|e| e.into_inner());
        if zeit < *z {
            return Err(Rueckwaerts {
                jetzt: *z,
                verlangt: Some(zeit),
            });
        }
        *z = auf_mikrosekunden(zeit);
        Ok(*z)
    }
}

impl Uhr for TestUhr {
    fn jetzt(&self) -> Timestamp {
        *self.zeit.lock().unwrap_or_else(|e| e.into_inner())
    }
}

/// Cuts off on whole microseconds (resolution of `timestamptz`).
pub fn auf_mikrosekunden(t: Timestamp) -> Timestamp {
    Timestamp::from_microsecond(t.as_microsecond()).unwrap_or(t)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn testuhr_nur_vorwaerts() {
        let start: Timestamp = "2027-01-04T08:00:00Z".parse().unwrap();
        let uhr = TestUhr::neu(start);
        assert_eq!(uhr.jetzt(), start);
        let tage14 = SignedDuration::from_hours(14 * 24);
        uhr.vorstellen(tage14).unwrap();
        assert_eq!(uhr.jetzt(), start.checked_add(tage14).unwrap());
        assert!(uhr.vorstellen(SignedDuration::from_secs(-1)).is_err());
        assert!(uhr.setzen(start).is_err());
        assert_eq!(uhr.jetzt(), start.checked_add(tage14).unwrap());
    }

    #[test]
    fn systemuhr_hat_mikrosekunden() {
        let t = SystemUhr.jetzt();
        assert_eq!(t.subsec_nanosecond() % 1000, 0);
    }
}
