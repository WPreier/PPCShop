//! Uhr für alle Dienste von PPCShop.
//!
//! ShopPlan ADR-16: Testuhr und Testdoppel gehören zur Architektur, sonst sind
//! Fristen (Rücktritt, Mahnstufen, Vertragslaufzeiten …) nicht prüfbar.
//! Jede Stelle, die "jetzt" braucht, bekommt eine [`Uhr`] übergeben und ruft
//! nie selbst `Utc::now()` auf.
//!
//! Die [`TestUhr`] läuft wie die Simulatoren in ShopTest nur **vorwärts**.

use std::sync::Mutex;

use chrono::{DateTime, Duration, DurationRound, TimeDelta, Utc};

/// Quelle der aktuellen Zeit (UTC, auf Mikrosekunden gerundet wie PostgreSQL).
pub trait Uhr: Send + Sync {
    fn jetzt(&self) -> DateTime<Utc>;
}

/// Echte Zeit des Servers (NTS-synchronisiert über chrony).
#[derive(Debug, Default, Clone, Copy)]
pub struct SystemUhr;

impl Uhr for SystemUhr {
    fn jetzt(&self) -> DateTime<Utc> {
        auf_mikrosekunden(Utc::now())
    }
}

/// Fest stehende Uhr für Tests, nur vorwärts verstellbar.
#[derive(Debug)]
pub struct TestUhr {
    zeit: Mutex<DateTime<Utc>>,
}

/// Fehler beim Verstellen der Testuhr.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Rueckwaerts {
    pub jetzt: DateTime<Utc>,
    pub verlangt: DateTime<Utc>,
}

impl std::fmt::Display for Rueckwaerts {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(
            f,
            "Testuhr läuft nur vorwärts: jetzt {}, verlangt {}",
            self.jetzt, self.verlangt
        )
    }
}

impl std::error::Error for Rueckwaerts {}

impl TestUhr {
    pub fn neu(start: DateTime<Utc>) -> Self {
        Self {
            zeit: Mutex::new(auf_mikrosekunden(start)),
        }
    }

    /// Stellt die Uhr um `dauer` vor. Negative Dauer wird abgelehnt.
    pub fn vorstellen(&self, dauer: Duration) -> Result<DateTime<Utc>, Rueckwaerts> {
        let mut z = self.zeit.lock().unwrap_or_else(|e| e.into_inner());
        let neu = *z + dauer;
        if neu < *z {
            return Err(Rueckwaerts {
                jetzt: *z,
                verlangt: neu,
            });
        }
        *z = auf_mikrosekunden(neu);
        Ok(*z)
    }

    /// Setzt die Uhr auf einen Zeitpunkt, der nicht vor dem aktuellen liegt.
    pub fn setzen(&self, zeit: DateTime<Utc>) -> Result<DateTime<Utc>, Rueckwaerts> {
        let mut z = self.zeit.lock().unwrap_or_else(|e| e.into_inner());
        if zeit < *z {
            return Err(Rueckwaerts {
                jetzt: *z,
                verlangt: zeit,
            });
        }
        *z = auf_mikrosekunden(zeit);
        Ok(*z)
    }
}

impl Uhr for TestUhr {
    fn jetzt(&self) -> DateTime<Utc> {
        *self.zeit.lock().unwrap_or_else(|e| e.into_inner())
    }
}

/// Schneidet auf ganze Mikrosekunden ab (Auflösung von `timestamptz`).
pub fn auf_mikrosekunden(t: DateTime<Utc>) -> DateTime<Utc> {
    t.duration_trunc(TimeDelta::microseconds(1)).unwrap_or(t)
}

#[cfg(test)]
mod tests {
    use super::*;
    use chrono::TimeZone;

    #[test]
    fn testuhr_nur_vorwaerts() {
        let start = Utc.with_ymd_and_hms(2027, 1, 4, 8, 0, 0).unwrap();
        let uhr = TestUhr::neu(start);
        assert_eq!(uhr.jetzt(), start);
        uhr.vorstellen(Duration::days(14)).unwrap();
        assert_eq!(uhr.jetzt(), start + Duration::days(14));
        assert!(uhr.vorstellen(Duration::seconds(-1)).is_err());
        assert!(uhr.setzen(start).is_err());
        assert_eq!(uhr.jetzt(), start + Duration::days(14));
    }

    #[test]
    fn systemuhr_hat_mikrosekunden() {
        let t = SystemUhr.jetzt();
        assert_eq!(t.timestamp_subsec_nanos() % 1000, 0);
    }
}
