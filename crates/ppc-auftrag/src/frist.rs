//! Deadlines in working days (O-91): Monday to Friday without Austrian public holidays.

use jiff::civil::Date;
use jiff::{Timestamp, ToSpan};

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

/// Public holidays under § 7 ARG (Arbeitsruhegesetz).
fn feiertag(d: Date) -> Result<bool, jiff::Error> {
    if matches!(
        (d.month(), d.day()),
        (1, 1) | (1, 6) | (5, 1) | (8, 15) | (10, 26) | (11, 1) | (12, 8) | (12, 25) | (12, 26)
    ) {
        return Ok(true);
    }
    let ostern = ostersonntag(d.year())?;
    // Easter Monday, Ascension Day, Whit Monday, Corpus Christi.
    for tage in [1, 39, 50, 60] {
        if ostern.checked_add(tage.days())? == d {
            return Ok(true);
        }
    }
    Ok(false)
}

/// The same time of day in Vienna, `n` working days later.
pub fn werktage_spaeter(ab: Timestamp, n: u32) -> Result<Timestamp, String> {
    let rechnen = || -> Result<Timestamp, jiff::Error> {
        let start = ab.in_tz("Europe/Vienna")?;
        let mut tag = start.date();
        let mut rest = n;
        while rest > 0 {
            tag = tag.tomorrow()?;
            if tag.weekday().to_monday_one_offset() <= 5 && !feiertag(tag)? {
                rest -= 1;
            }
        }
        Ok(start.with().date(tag).build()?.timestamp())
    };
    rechnen().map_err(|e| e.to_string())
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used)]
    use super::*;
    use jiff::civil::date;

    fn nach(ab: &str, n: u32) -> String {
        werktage_spaeter(ab.parse().unwrap(), n)
            .unwrap()
            .to_string()
    }

    #[test]
    fn ostern() {
        assert_eq!(ostersonntag(2026).unwrap(), date(2026, 4, 5));
        assert_eq!(ostersonntag(2027).unwrap(), date(2027, 3, 28));
        assert_eq!(ostersonntag(2038).unwrap(), date(2038, 4, 25));
    }

    #[test]
    fn wochenende_feiertag_und_sommerzeit() {
        // Monday → Wednesday.
        assert_eq!(nach("2027-02-01T08:00:00Z", 2), "2027-02-03T08:00:00Z");
        // Friday → Tuesday.
        assert_eq!(nach("2027-02-05T08:00:00Z", 2), "2027-02-09T08:00:00Z");
        // Friday before Easter → Easter Monday is free → Wednesday; summer time begins on Sunday,
        // the time of day in Vienna stays 9:00.
        assert_eq!(nach("2027-03-26T08:00:00Z", 2), "2027-03-31T07:00:00Z");
        // 23 December 2026 (Wednesday): 24 and 28 December are working days, 25 to 27 are not.
        assert_eq!(nach("2026-12-23T08:00:00Z", 2), "2026-12-28T08:00:00Z");
    }
}
