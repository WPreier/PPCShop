//! Hours in which PPC can be reached (docs/kunden-auftraege.md, A-AUF-06, A-AUF-10).
//!
//! The values are settings of the shop, see `ppc_kunde::vorgabe`. This module only calculates.
//! All times of day are times in Vienna.

use jiff::civil::{Date, Time};
use jiff::{Timestamp, ToSpan, ZonedDateTime};

const ORT: &str = "Europe/Vienna";
/// Longest search for an opening day; a calendar without any day must not loop forever.
const SUCHE_TAGE: u32 = 400;

/// Countries whose nationwide public holidays the shop knows.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Land {
    At,
    De,
    Hu,
}

impl Land {
    pub const ALLE: [Land; 3] = [Self::At, Self::De, Self::Hu];

    pub fn als_text(self) -> &'static str {
        match self {
            Self::At => "AT",
            Self::De => "DE",
            Self::Hu => "HU",
        }
    }

    pub fn aus_text(t: &str) -> Option<Self> {
        Self::ALLE.into_iter().find(|l| l.als_text() == t)
    }

    /// Holidays with a fixed date (month, day).
    fn feste(self) -> &'static [(i8, i8)] {
        match self {
            // § 7 ARG.
            Self::At => &[
                (1, 1),
                (1, 6),
                (5, 1),
                (8, 15),
                (10, 26),
                (11, 1),
                (12, 8),
                (12, 25),
                (12, 26),
            ],
            // Only what applies in all federal states.
            Self::De => &[(1, 1), (5, 1), (10, 3), (12, 25), (12, 26)],
            // 24 December is a day off as well.
            Self::Hu => &[
                (1, 1),
                (3, 15),
                (5, 1),
                (8, 20),
                (10, 23),
                (11, 1),
                (12, 24),
                (12, 25),
                (12, 26),
            ],
        }
    }

    /// Holidays by their distance from Easter Sunday in days: Good Friday -2, Easter Monday 1,
    /// Ascension Day 39, Whit Monday 50, Corpus Christi 60.
    fn bewegliche(self) -> &'static [i32] {
        match self {
            Self::At => &[1, 39, 50, 60],
            Self::De => &[-2, 1, 39, 50],
            Self::Hu => &[-2, 1, 50],
        }
    }
}

/// Easter Sunday (Gregorian calendar, algorithm of Meeus/Jones/Butcher).
fn ostersonntag(jahr: i16) -> Result<Date, jiff::Error> {
    let j = i32::from(jahr);
    let (a, b, c) = (j % 19, j / 100, j % 100);
    let h = (19 * a + b - b / 4 - (b - (b + 8) / 25 + 1) / 3 + 15) % 30;
    let l = (32 + 2 * (b % 4) + 2 * (c / 4) - h - c % 4) % 7;
    let m = (a + 11 * h + 22 * l) / 451;
    let n = h + l - 7 * m + 114;
    Date::new(jahr, (n / 31) as i8, (n % 31 + 1) as i8)
}

/// Is `d` a nationwide public holiday in this country?
pub fn feiertag(d: Date, land: Land) -> Result<bool, jiff::Error> {
    if land.feste().contains(&(d.month(), d.day())) {
        return Ok(true);
    }
    let ostern = ostersonntag(d.year())?;
    for tage in land.bewegliche() {
        if ostern.checked_add(tage.days())? == d {
            return Ok(true);
        }
    }
    Ok(false)
}

/// Opening hours: the same hours on each of the weekdays, closed on the holidays of the countries.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Erreichbarkeit {
    /// 1 = Monday to 7 = Sunday.
    pub tage: Vec<i16>,
    pub von: Time,
    /// From this time on it is closed.
    pub bis: Time,
    pub feiertage: Vec<Land>,
}

impl Erreichbarkeit {
    fn offener_tag(&self, d: Date) -> Result<bool, jiff::Error> {
        if !self
            .tage
            .contains(&d.weekday().to_monday_one_offset().into())
        {
            return Ok(false);
        }
        for l in &self.feiertage {
            if feiertag(d, *l)? {
                return Ok(false);
            }
        }
        Ok(true)
    }

    /// The first opening day after `d`.
    fn naechster_tag(&self, mut d: Date) -> Result<Date, jiff::Error> {
        for _ in 0..SUCHE_TAGE {
            d = d.tomorrow()?;
            if self.offener_tag(d)? {
                return Ok(d);
            }
        }
        Err(jiff::Error::from_args(format_args!(
            "kein Tag mit Erreichbarkeit gefunden"
        )))
    }

    fn ab(&self, t: Timestamp) -> Result<ZonedDateTime, jiff::Error> {
        let z = t.in_tz(ORT)?;
        let heute = self.offener_tag(z.date())?;
        if heute && z.time() >= self.von && z.time() < self.bis {
            return Ok(z);
        }
        let tag = if heute && z.time() < self.von {
            z.date()
        } else {
            self.naechster_tag(z.date())?
        };
        tag.to_datetime(self.von).in_tz(ORT)
    }

    /// `t` itself if it is open then, otherwise the next opening.
    pub fn naechste_oeffnung(&self, t: Timestamp) -> Result<Timestamp, String> {
        self.ab(t).map(|z| z.timestamp()).map_err(|e| e.to_string())
    }

    pub fn offen(&self, t: Timestamp) -> Result<bool, String> {
        Ok(self.naechste_oeffnung(t)? == t)
    }

    /// `n` opening days after `t`, at the same time of day. Outside the hours the time runs from
    /// the next opening.
    pub fn spaeter(&self, t: Timestamp, n: u32) -> Result<Timestamp, String> {
        let rechnen = || {
            let start = self.ab(t)?;
            let mut tag = start.date();
            for _ in 0..n {
                tag = self.naechster_tag(tag)?;
            }
            Ok(tag.to_datetime(start.time()).in_tz(ORT)?.timestamp())
        };
        rechnen().map_err(|e: jiff::Error| e.to_string())
    }
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used)]
    use super::*;
    use jiff::civil::{date, time};

    fn ppc() -> Erreichbarkeit {
        Erreichbarkeit {
            tage: vec![1, 2, 3, 4],
            von: time(9, 0, 0, 0),
            bis: time(17, 0, 0, 0),
            feiertage: Land::ALLE.to_vec(),
        }
    }

    fn offen(t: &str) -> bool {
        ppc().offen(t.parse().unwrap()).unwrap()
    }

    fn nach(t: &str, n: u32) -> String {
        ppc().spaeter(t.parse().unwrap(), n).unwrap().to_string()
    }

    #[test]
    fn ostern() {
        assert_eq!(ostersonntag(2026).unwrap(), date(2026, 4, 5));
        assert_eq!(ostersonntag(2027).unwrap(), date(2027, 3, 28));
        assert_eq!(ostersonntag(2038).unwrap(), date(2038, 4, 25));
    }

    #[test]
    fn feiertage_je_land() {
        let f = |d, erwartet: [bool; 3]| {
            assert_eq!(
                Land::ALLE.map(|l| feiertag(d, l).unwrap()),
                erwartet,
                "{d} AT/DE/HU"
            );
        };
        f(date(2027, 3, 26), [false, true, true]); // Good Friday
        f(date(2027, 3, 29), [true, true, true]); // Easter Monday
        f(date(2027, 5, 6), [true, true, false]); // Ascension Day
        f(date(2027, 5, 17), [true, true, true]); // Whit Monday
        f(date(2027, 5, 27), [true, false, false]); // Corpus Christi
        f(date(2027, 3, 15), [false, false, true]);
        f(date(2028, 10, 3), [false, true, false]);
        f(date(2026, 10, 26), [true, false, false]);
        f(date(2026, 12, 24), [false, false, true]);
        f(date(2027, 2, 1), [false, false, false]);
    }

    #[test]
    fn montag_bis_donnerstag_neun_bis_siebzehn_uhr() {
        // Winter time: 9:00 in Vienna is 8:00 UTC.
        assert!(!offen("2027-02-01T07:59:59Z"));
        assert!(offen("2027-02-01T08:00:00Z"));
        assert!(offen("2027-02-04T15:59:59Z"));
        assert!(!offen("2027-02-04T16:00:00Z"));
        assert!(!offen("2027-02-05T10:00:00Z")); // Friday
        assert!(!offen("2027-03-15T10:00:00Z")); // Monday, holiday in Hungary
        assert!(offen("2027-06-07T07:00:00Z")); // summer time
    }

    #[test]
    fn frist_zaehlt_nur_erreichbare_tage() {
        // Monday → Wednesday, Thursday → Tuesday.
        assert_eq!(nach("2027-02-01T09:00:00Z", 2), "2027-02-03T09:00:00Z");
        assert_eq!(nach("2027-02-04T09:00:00Z", 2), "2027-02-09T09:00:00Z");
        // Friday evening: runs from Monday 9:00.
        assert_eq!(nach("2027-02-05T19:00:00Z", 2), "2027-02-10T08:00:00Z");
        // Early on an opening day: runs from 9:00 of the same day.
        assert_eq!(nach("2027-02-01T03:00:00Z", 0), "2027-02-01T08:00:00Z");
        // Thursday before Easter → Easter Monday is free → Wednesday, summer time.
        assert_eq!(nach("2027-03-25T09:00:00Z", 2), "2027-03-31T08:00:00Z");
        // 23 December 2026: 24 December and 1 January are free.
        assert_eq!(nach("2026-12-23T09:00:00Z", 2), "2026-12-29T09:00:00Z");
    }

    #[test]
    fn ohne_offenen_tag_ein_fehler() {
        let e = Erreichbarkeit {
            tage: vec![],
            ..ppc()
        };
        assert!(e.offen("2027-02-01T08:00:00Z".parse().unwrap()).is_err());
    }
}
