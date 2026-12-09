//! Belegnummern und Zahlungsreferenzen (Vorgabe Wolfgang Preier, 9.12.2026).
//!
//! **Belegnummer:** `<Kreis>-<Jahr>-<laufende Nummer, 6 Stellen>`, z. B.
//! `RE-2027-000001`. Der Kreis sind zwei Großbuchstaben (AN, AU, RE, GU, LS, MA),
//! die Nummer läuft je Kreis und Jahr lückenlos von 000001 bis 999999.
//!
//! **Zahlungsreferenz:** dieselbe Nummer nur aus Ziffern, für den Verwendungszweck
//! von Überweisungen, Kartenzahlungen und SEPA-Lastschriften:
//!
//! 1. Jeder Buchstabe des Kreises wird durch seinen dezimalen ASCII-Code ersetzt
//!    (A = 65 … Z = 90, immer zweistellig): `RE` → `8269`.
//! 2. Dahinter Jahr und Nummer: `82692027000001` (14 Ziffern).
//! 3. Prüfziffer wie bei der IBAN (ISO 7064 MOD 97-10): zwei Nullen anhängen,
//!    Rest bei Division durch 97 bilden, von 98 abziehen:
//!    `8269202700000100 mod 97 = 5`, `98 − 5 = 93`.
//! 4. Die Prüfziffer steht vorne: `9382692027000001` (16 Ziffern).
//!
//! **Prüfung:** die ersten zwei Ziffern ans Ende stellen, die Zahl mod 97 muss 1
//! ergeben: `8269202700000193 mod 97 = 1`. Damit fallen jede einzelne falsche
//! Ziffer und jeder Dreher zweier benachbarter Ziffern sicher auf.

use std::fmt;

/// Kleinste und größte laufende Nummer.
pub const NUMMER_MAX: u32 = 999_999;

/// Eine Belegnummer wie `RE-2027-000001`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct Belegnummer {
    kreis: [u8; 2],
    jahr: u16,
    nummer: u32,
}

/// Fehler beim Lesen oder Bilden.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum BelegFehler {
    Kreis,
    Jahr,
    Nummer,
    Format,
    /// Die Prüfziffer passt nicht (Tipp- oder Lesefehler).
    Pruefziffer,
}

impl fmt::Display for BelegFehler {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Self::Kreis => "Kreis: zwei Großbuchstaben A bis Z",
            Self::Jahr => "Jahr: 2026 bis 2999",
            Self::Nummer => "Nummer: 1 bis 999999",
            Self::Format => "Format: <Kreis>-<Jahr>-<6 Ziffern> bzw. 16 Ziffern",
            Self::Pruefziffer => "Prüfziffer passt nicht",
        })
    }
}

impl std::error::Error for BelegFehler {}

impl Belegnummer {
    pub fn neu(kreis: &str, jahr: u16, nummer: u32) -> Result<Self, BelegFehler> {
        let k: [u8; 2] = kreis
            .as_bytes()
            .try_into()
            .map_err(|_| BelegFehler::Kreis)?;
        if !k.iter().all(u8::is_ascii_uppercase) {
            return Err(BelegFehler::Kreis);
        }
        if !(2026..=2999).contains(&jahr) {
            return Err(BelegFehler::Jahr);
        }
        if !(1..=NUMMER_MAX).contains(&nummer) {
            return Err(BelegFehler::Nummer);
        }
        Ok(Self {
            kreis: k,
            jahr,
            nummer,
        })
    }

    pub fn kreis(&self) -> &str {
        // Nur ASCII-Großbuchstaben, siehe `neu`.
        std::str::from_utf8(&self.kreis).unwrap_or("??")
    }

    pub fn jahr(&self) -> u16 {
        self.jahr
    }

    pub fn nummer(&self) -> u32 {
        self.nummer
    }

    /// Die 14 Ziffern ohne Prüfziffer, z. B. `82692027000001`.
    fn kern(&self) -> u64 {
        let k = u64::from(self.kreis[0]) * 100 + u64::from(self.kreis[1]);
        (k * 10_000 + u64::from(self.jahr)) * 1_000_000 + u64::from(self.nummer)
    }

    /// Prüfziffer nach ISO 7064 MOD 97-10 (02 bis 98).
    pub fn pruefziffer(&self) -> u8 {
        // kern < 10^14, also kern·100 < 10^16 < 2^64.
        let rest = (self.kern() * 100) % 97;
        u8::try_from(98 - rest).unwrap_or(0)
    }

    /// Zahlungsreferenz aus 16 Ziffern, z. B. `9382692027000001`.
    pub fn zahlungsreferenz(&self) -> String {
        format!("{:02}{:014}", self.pruefziffer(), self.kern())
    }

    /// Zahlungsreferenz in Vierergruppen zum Abtippen, z. B. `9382 6920 2700 0001`.
    pub fn zahlungsreferenz_gruppiert(&self) -> String {
        let r = self.zahlungsreferenz();
        let b = r.as_bytes();
        b.chunks(4)
            .map(|c| std::str::from_utf8(c).unwrap_or(""))
            .collect::<Vec<_>>()
            .join(" ")
    }

    /// Liest eine Zahlungsreferenz. Leerzeichen und Bindestriche werden
    /// übergangen (Kunden tippen in Gruppen). Prüft die Prüfziffer.
    pub fn aus_zahlungsreferenz(text: &str) -> Result<Self, BelegFehler> {
        let z: Vec<u8> = text
            .bytes()
            .filter(|b| !matches!(b, b' ' | b'-' | b'\t'))
            .collect();
        if z.len() != 16 || !z.iter().all(u8::is_ascii_digit) {
            return Err(BelegFehler::Format);
        }
        let zahl = |s: &[u8]| s.iter().fold(0u64, |a, d| a * 10 + u64::from(d - b'0'));
        // Erste zwei Ziffern ans Ende: Rest 1.
        let umgestellt = zahl(&z[2..]) * 100 + zahl(&z[..2]);
        if umgestellt % 97 != 1 {
            return Err(BelegFehler::Pruefziffer);
        }
        let k1 = u8::try_from(zahl(&z[2..4])).map_err(|_| BelegFehler::Kreis)?;
        let k2 = u8::try_from(zahl(&z[4..6])).map_err(|_| BelegFehler::Kreis)?;
        let jahr = u16::try_from(zahl(&z[6..10])).map_err(|_| BelegFehler::Jahr)?;
        let nummer = u32::try_from(zahl(&z[10..])).map_err(|_| BelegFehler::Nummer)?;
        let kreis = [k1, k2];
        Self::neu(
            std::str::from_utf8(&kreis).map_err(|_| BelegFehler::Kreis)?,
            jahr,
            nummer,
        )
    }

    /// Sucht in einem Verwendungszweck (Freitext aus camt.053/054) eine gültige
    /// Zahlungsreferenz: 16 Ziffern am Stück oder in Vierergruppen.
    pub fn im_text_finden(text: &str) -> Vec<Self> {
        let ziffern_und_trenner: Vec<(usize, u8)> = text.bytes().enumerate().collect();
        let mut gefunden = Vec::new();
        let mut i = 0;
        while i < ziffern_und_trenner.len() {
            let (_, b) = ziffern_und_trenner[i];
            if !b.is_ascii_digit() {
                i += 1;
                continue;
            }
            // Ziffernfolge mit einzelnen Leerzeichen dazwischen sammeln.
            let mut z = Vec::new();
            let mut j = i;
            while j < ziffern_und_trenner.len() {
                let c = ziffern_und_trenner[j].1;
                if c.is_ascii_digit() {
                    z.push(c);
                } else if c != b' ' {
                    break;
                }
                j += 1;
            }
            if z.len() == 16
                && let Ok(n) = Self::aus_zahlungsreferenz(std::str::from_utf8(&z).unwrap_or(""))
            {
                gefunden.push(n);
            }
            i = j.max(i + 1);
        }
        gefunden
    }
}

impl fmt::Display for Belegnummer {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}-{}-{:06}", self.kreis(), self.jahr, self.nummer)
    }
}

impl std::str::FromStr for Belegnummer {
    type Err = BelegFehler;

    fn from_str(s: &str) -> Result<Self, Self::Err> {
        let mut t = s.split('-');
        let (Some(k), Some(j), Some(n), None) = (t.next(), t.next(), t.next(), t.next()) else {
            return Err(BelegFehler::Format);
        };
        if j.len() != 4 || n.len() != 6 || !(j.bytes().chain(n.bytes()).all(|b| b.is_ascii_digit()))
        {
            return Err(BelegFehler::Format);
        }
        Self::neu(
            k,
            j.parse().map_err(|_| BelegFehler::Jahr)?,
            n.parse().map_err(|_| BelegFehler::Nummer)?,
        )
    }
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used)]
    use super::*;

    #[test]
    fn beispiel_von_wolfgang() {
        let n: Belegnummer = "RE-2027-000001".parse().unwrap();
        assert_eq!(n.pruefziffer(), 93);
        assert_eq!(n.zahlungsreferenz(), "9382692027000001");
        assert_eq!(n.zahlungsreferenz_gruppiert(), "9382 6920 2700 0001");
        assert_eq!(
            Belegnummer::aus_zahlungsreferenz("9382692027000001").unwrap(),
            n
        );
        assert_eq!(
            Belegnummer::aus_zahlungsreferenz("9382 6920 2700 0001").unwrap(),
            n
        );
        assert_eq!(n.to_string(), "RE-2027-000001");
    }

    #[test]
    fn alle_kreise_und_grenzen() {
        for k in ["AN", "AU", "RE", "GU", "LS", "MA"] {
            for nr in [1, 2, 42, 99_999, 100_000, 999_999] {
                let n = Belegnummer::neu(k, 2027, nr).unwrap();
                let r = n.zahlungsreferenz();
                assert_eq!(r.len(), 16);
                assert_eq!(Belegnummer::aus_zahlungsreferenz(&r).unwrap(), n);
                assert!((2..=98).contains(&n.pruefziffer()));
                assert_eq!(n.to_string().parse::<Belegnummer>().unwrap(), n);
            }
        }
        assert_eq!(Belegnummer::neu("RE", 2027, 0), Err(BelegFehler::Nummer));
        assert_eq!(
            Belegnummer::neu("RE", 2027, 1_000_000),
            Err(BelegFehler::Nummer)
        );
        assert_eq!(Belegnummer::neu("re", 2027, 1), Err(BelegFehler::Kreis));
        assert!("RE-2027-00001".parse::<Belegnummer>().is_err());
    }

    #[test]
    fn jeder_einzelfehler_und_jeder_dreher_faellt_auf() {
        let r = Belegnummer::neu("GU", 2031, 123_456)
            .unwrap()
            .zahlungsreferenz();
        let b = r.as_bytes();
        for i in 0..16 {
            for d in b'0'..=b'9' {
                if d == b[i] {
                    continue;
                }
                let mut f = b.to_vec();
                f[i] = d;
                assert!(
                    Belegnummer::aus_zahlungsreferenz(std::str::from_utf8(&f).unwrap()).is_err()
                );
            }
            if i < 15 && b[i] != b[i + 1] {
                let mut f = b.to_vec();
                f.swap(i, i + 1);
                assert!(
                    Belegnummer::aus_zahlungsreferenz(std::str::from_utf8(&f).unwrap()).is_err()
                );
            }
        }
    }

    #[test]
    fn im_verwendungszweck_finden() {
        let n = Belegnummer::neu("RE", 2027, 1).unwrap();
        let g = Belegnummer::neu("AU", 2027, 815).unwrap();
        let t = format!(
            "Zahlung {} und {} Danke, Kd 1234567890123456",
            n.zahlungsreferenz_gruppiert(),
            g.zahlungsreferenz()
        );
        assert_eq!(Belegnummer::im_text_finden(&t), vec![n, g]);
    }
}

#[cfg(test)]
mod faq {
    //! Die Shop-FAQ F-ZA-01 bis F-ZA-04 (oeffentlich/faq/zahlung-referenz.md)
    //! rechnet ein Beispiel vor. Dieser Test hält Text und Programm gleich.
    #![allow(clippy::unwrap_used)]
    use super::*;

    const FAQ: &str = include_str!("../../../oeffentlich/faq/zahlung-referenz.md");
    const DOKU: &str = include_str!("../../../docs/zahlungsreferenz.md");

    #[test]
    fn beispiel_in_faq_und_doku_stimmt() {
        let n: Belegnummer = "RE-2027-000001".parse().unwrap();
        for text in [FAQ, DOKU] {
            assert!(text.contains(&n.to_string()));
            assert!(text.contains(&n.zahlungsreferenz()));
            assert!(text.contains(&n.zahlungsreferenz_gruppiert()));
            assert!(text.contains("8269202700000100"));
            assert!(text.contains("8269202700000193"));
        }
        assert_eq!((8_269_202_700_000_100u64 % 97), 5);
        assert_eq!((8_269_202_700_000_193u64 % 97), 1);
        assert!(Belegnummer::aus_zahlungsreferenz("9382692027000002").is_err());
        // ASCII-Codes der Kreise wie in F-ZA-03.
        for (k, codes) in [
            ("AN", "65 78"),
            ("AU", "65 85"),
            ("GU", "71 85"),
            ("LS", "76 83"),
            ("MA", "77 65"),
        ] {
            let b = k.as_bytes();
            assert_eq!(format!("{} {}", b[0], b[1]), codes);
            assert!(FAQ.contains(&format!("{k} (")) && FAQ.contains(codes));
        }
    }
}
