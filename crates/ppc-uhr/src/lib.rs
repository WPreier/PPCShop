//! Uhr für alle Dienste von PPCShop.
//!
//! ShopPlan ADR-16: Testuhr und Testdoppel gehören zur Architektur, sonst sind
//! Fristen (Rücktritt, Mahnstufen, Vertragslaufzeiten …) nicht prüfbar.
//! Jede Stelle, die "jetzt" braucht, bekommt eine [`Uhr`] übergeben und ruft
//! nie selbst `Timestamp::now()` auf.
//!
//! Die [`TestUhr`] läuft wie die Simulatoren in ShopTest nur **vorwärts**.

use std::sync::Mutex;

use jiff::{SignedDuration, Timestamp};

/// Quelle der aktuellen Zeit (UTC, auf Mikrosekunden abgeschnitten wie PostgreSQL).
pub trait Uhr: Send + Sync {
    fn jetzt(&self) -> Timestamp;
}

/// Echte Zeit des Servers (NTS-synchronisiert über chrony).
#[derive(Debug, Default, Clone, Copy)]
pub struct SystemUhr;

impl Uhr for SystemUhr {
    fn jetzt(&self) -> Timestamp {
        auf_mikrosekunden(Timestamp::now())
    }
}

/// Fest stehende Uhr für Tests, nur vorwärts verstellbar.
#[derive(Debug)]
pub struct TestUhr {
    zeit: Mutex<Timestamp>,
}

/// Fehler beim Verstellen der Testuhr.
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

    /// Stellt die Uhr um `dauer` vor. Negative Dauer wird abgelehnt.
    pub fn vorstellen(&self, dauer: SignedDuration) -> Result<Timestamp, Rueckwaerts> {
        let jetzt = self.jetzt();
        let neu = jetzt.checked_add(dauer).map_err(|_| Rueckwaerts {
            jetzt,
            verlangt: None,
        })?;
        self.setzen(neu)
    }

    /// Setzt die Uhr auf einen Zeitpunkt, der nicht vor dem aktuellen liegt.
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

/// Schneidet auf ganze Mikrosekunden ab (Auflösung von `timestamptz`).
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
