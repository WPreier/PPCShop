//! Kleiner, strenger CBOR-Leser (RFC 8949) nur für WebAuthn.
//!
//! Gelesen werden nur die Formen, die in `attestationObject` und in COSE-Schlüsseln
//! vorkommen: ganze Zahlen, Byte- und Textketten, Felder, Tabellen, `true`,
//! `false`, `null`. Unbestimmte Längen, Gleitkomma und Tags werden abgelehnt.
//! Tiefe und Länge sind begrenzt, damit fremde Eingaben keinen Speicher fressen.

/// Ein CBOR-Wert.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Wert {
    Zahl(i128),
    Bytes(Vec<u8>),
    Text(String),
    Feld(Vec<Wert>),
    Tabelle(Vec<(Wert, Wert)>),
    Bool(bool),
    Null,
}

impl Wert {
    /// Eintrag einer Tabelle mit ganzzahligem Schlüssel (COSE).
    pub fn feld_zahl(&self, k: i128) -> Option<&Wert> {
        match self {
            Wert::Tabelle(t) => t.iter().find(|(a, _)| *a == Wert::Zahl(k)).map(|(_, b)| b),
            _ => None,
        }
    }

    /// Eintrag einer Tabelle mit Textschlüssel (`attestationObject`).
    pub fn feld_text(&self, k: &str) -> Option<&Wert> {
        match self {
            Wert::Tabelle(t) => t
                .iter()
                .find(|(a, _)| matches!(a, Wert::Text(s) if s == k))
                .map(|(_, b)| b),
            _ => None,
        }
    }

    pub fn als_zahl(&self) -> Option<i128> {
        match self {
            Wert::Zahl(z) => Some(*z),
            _ => None,
        }
    }

    pub fn als_bytes(&self) -> Option<&[u8]> {
        match self {
            Wert::Bytes(b) => Some(b),
            _ => None,
        }
    }

    pub fn als_text(&self) -> Option<&str> {
        match self {
            Wert::Text(t) => Some(t),
            _ => None,
        }
    }
}

/// Fehler beim Lesen.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CborFehler(pub &'static str);

impl std::fmt::Display for CborFehler {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "CBOR: {}", self.0)
    }
}

const TIEFE_MAX: usize = 8;
const EINTRAEGE_MAX: u64 = 64;

/// Liest genau einen Wert vom Anfang und gibt die Zahl der gelesenen Bytes zurück.
pub fn lesen_anfang(daten: &[u8]) -> Result<(Wert, usize), CborFehler> {
    let mut l = Leser { d: daten, pos: 0 };
    let w = l.wert(0)?;
    Ok((w, l.pos))
}

/// Liest genau einen Wert; danach dürfen keine Bytes mehr folgen.
pub fn lesen(daten: &[u8]) -> Result<Wert, CborFehler> {
    let (w, n) = lesen_anfang(daten)?;
    if n != daten.len() {
        return Err(CborFehler("Bytes nach dem Wert"));
    }
    Ok(w)
}

struct Leser<'a> {
    d: &'a [u8],
    pos: usize,
}

impl Leser<'_> {
    fn byte(&mut self) -> Result<u8, CborFehler> {
        let b = *self.d.get(self.pos).ok_or(CborFehler("zu kurz"))?;
        self.pos += 1;
        Ok(b)
    }

    fn stueck(&mut self, n: u64) -> Result<&[u8], CborFehler> {
        let n = usize::try_from(n).map_err(|_| CborFehler("Länge"))?;
        let ende = self.pos.checked_add(n).ok_or(CborFehler("Länge"))?;
        let s = self.d.get(self.pos..ende).ok_or(CborFehler("zu kurz"))?;
        self.pos = ende;
        Ok(s)
    }

    fn argument(&mut self, info: u8) -> Result<u64, CborFehler> {
        let n = match info {
            0..=23 => return Ok(u64::from(info)),
            24 => 1,
            25 => 2,
            26 => 4,
            27 => 8,
            _ => return Err(CborFehler("unbestimmte Länge oder reserviert")),
        };
        let mut v = 0u64;
        for b in self.stueck(n)? {
            v = (v << 8) | u64::from(*b);
        }
        // Kürzeste Form verlangen (deterministisches CBOR, CTAP2).
        let kuerzer = match n {
            1 => v < 24,
            2 => v <= 0xff,
            4 => v <= 0xffff,
            _ => v <= 0xffff_ffff,
        };
        if kuerzer {
            return Err(CborFehler("nicht kürzeste Form"));
        }
        Ok(v)
    }

    fn wert(&mut self, tiefe: usize) -> Result<Wert, CborFehler> {
        if tiefe > TIEFE_MAX {
            return Err(CborFehler("zu tief verschachtelt"));
        }
        let kopf = self.byte()?;
        let (art, info) = (kopf >> 5, kopf & 0x1f);
        match art {
            0 => Ok(Wert::Zahl(i128::from(self.argument(info)?))),
            1 => Ok(Wert::Zahl(-1 - i128::from(self.argument(info)?))),
            2 => {
                let n = self.argument(info)?;
                Ok(Wert::Bytes(self.stueck(n)?.to_vec()))
            }
            3 => {
                let n = self.argument(info)?;
                let s =
                    std::str::from_utf8(self.stueck(n)?).map_err(|_| CborFehler("kein UTF-8"))?;
                Ok(Wert::Text(s.to_string()))
            }
            4 => {
                let n = self.argument(info)?;
                if n > EINTRAEGE_MAX {
                    return Err(CborFehler("zu viele Einträge"));
                }
                let mut v = Vec::new();
                for _ in 0..n {
                    v.push(self.wert(tiefe + 1)?);
                }
                Ok(Wert::Feld(v))
            }
            5 => {
                let n = self.argument(info)?;
                if n > EINTRAEGE_MAX {
                    return Err(CborFehler("zu viele Einträge"));
                }
                let mut v: Vec<(Wert, Wert)> = Vec::new();
                for _ in 0..n {
                    let k = self.wert(tiefe + 1)?;
                    if v.iter().any(|(a, _)| *a == k) {
                        return Err(CborFehler("doppelter Schlüssel"));
                    }
                    let w = self.wert(tiefe + 1)?;
                    v.push((k, w));
                }
                Ok(Wert::Tabelle(v))
            }
            7 => match info {
                20 => Ok(Wert::Bool(false)),
                21 => Ok(Wert::Bool(true)),
                22 => Ok(Wert::Null),
                _ => Err(CborFehler("Gleitkomma oder einfacher Wert nicht erlaubt")),
            },
            _ => Err(CborFehler("Tags nicht erlaubt")),
        }
    }
}

/// Schreiber für Tests und für Testvektoren (gleiche Teilmenge, kürzeste Form).
pub mod schreiben {
    use super::Wert;

    fn kopf(art: u8, n: u64, aus: &mut Vec<u8>) {
        let a = art << 5;
        if n < 24 {
            aus.push(a | n as u8);
        } else if n <= 0xff {
            aus.extend([a | 24, n as u8]);
        } else if n <= 0xffff {
            aus.push(a | 25);
            aus.extend((n as u16).to_be_bytes());
        } else if n <= 0xffff_ffff {
            aus.push(a | 26);
            aus.extend((n as u32).to_be_bytes());
        } else {
            aus.push(a | 27);
            aus.extend(n.to_be_bytes());
        }
    }

    pub fn wert(w: &Wert, aus: &mut Vec<u8>) {
        match w {
            Wert::Zahl(z) if *z >= 0 => kopf(0, *z as u64, aus),
            Wert::Zahl(z) => kopf(1, (-1 - *z) as u64, aus),
            Wert::Bytes(b) => {
                kopf(2, b.len() as u64, aus);
                aus.extend(b);
            }
            Wert::Text(t) => {
                kopf(3, t.len() as u64, aus);
                aus.extend(t.as_bytes());
            }
            Wert::Feld(v) => {
                kopf(4, v.len() as u64, aus);
                v.iter().for_each(|x| wert(x, aus));
            }
            Wert::Tabelle(v) => {
                kopf(5, v.len() as u64, aus);
                for (k, x) in v {
                    wert(k, aus);
                    wert(x, aus);
                }
            }
            Wert::Bool(false) => aus.push(0xf4),
            Wert::Bool(true) => aus.push(0xf5),
            Wert::Null => aus.push(0xf6),
        }
    }

    pub fn bytes(w: &Wert) -> Vec<u8> {
        let mut v = Vec::new();
        wert(w, &mut v);
        v
    }
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used)]
    use super::*;

    #[test]
    fn rfc8949_beispiele() {
        // Anhang A von RFC 8949.
        assert_eq!(lesen(&[0x00]).unwrap(), Wert::Zahl(0));
        assert_eq!(lesen(&[0x17]).unwrap(), Wert::Zahl(23));
        assert_eq!(lesen(&[0x18, 0x18]).unwrap(), Wert::Zahl(24));
        assert_eq!(lesen(&[0x19, 0x03, 0xe8]).unwrap(), Wert::Zahl(1000));
        assert_eq!(lesen(&[0x20]).unwrap(), Wert::Zahl(-1));
        assert_eq!(lesen(&[0x38, 0x63]).unwrap(), Wert::Zahl(-100));
        assert_eq!(
            lesen(&[0x1b, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff]).unwrap(),
            Wert::Zahl(18_446_744_073_709_551_615)
        );
        assert_eq!(
            lesen(&[0x64, 0x49, 0x45, 0x54, 0x46]).unwrap(),
            Wert::Text("IETF".into())
        );
        assert_eq!(
            lesen(&[0xa2, 0x01, 0x02, 0x03, 0x04]).unwrap(),
            Wert::Tabelle(vec![
                (Wert::Zahl(1), Wert::Zahl(2)),
                (Wert::Zahl(3), Wert::Zahl(4))
            ])
        );
        assert_eq!(lesen(&[0xf5]).unwrap(), Wert::Bool(true));
    }

    #[test]
    fn ablehnungen() {
        // unbestimmte Länge, Gleitkomma, Tag, nicht kürzeste Form, Rest, doppelter Schlüssel
        for d in [
            &[0x5f, 0x41, 0x00, 0xff][..],
            &[0xf9, 0x3c, 0x00],
            &[0xc0, 0x00],
            &[0x18, 0x05],
            &[0x00, 0x00],
            &[0xa2, 0x01, 0x02, 0x01, 0x03],
            &[0x42, 0x00],
            &[0x62, 0xff, 0xfe],
        ] {
            assert!(lesen(d).is_err(), "{d:02x?}");
        }
        // zu tief
        let mut tief = vec![0x81; 20];
        tief.push(0x00);
        assert!(lesen(&tief).is_err());
        // riesige angebliche Länge
        assert!(lesen(&[0x5b, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff]).is_err());
    }

    #[test]
    fn hin_und_zurueck() {
        let w = Wert::Tabelle(vec![
            (Wert::Zahl(1), Wert::Zahl(2)),
            (Wert::Zahl(-1), Wert::Bytes(vec![7; 300])),
            (
                Wert::Text("fmt".into()),
                Wert::Feld(vec![Wert::Null, Wert::Bool(false)]),
            ),
            (Wert::Zahl(-257), Wert::Zahl(70_000)),
        ]);
        assert_eq!(lesen(&schreiben::bytes(&w)).unwrap(), w);
    }

    #[test]
    fn zufaellige_eingaben_brechen_nie() {
        // Einfacher Fuzz-Lauf ohne weitere Abhängigkeit (xorshift).
        let mut x: u64 = 0x9e37_79b9_7f4a_7c15;
        for _ in 0..20_000 {
            let mut d = Vec::new();
            for _ in 0..(x % 40) {
                x ^= x << 13;
                x ^= x >> 7;
                x ^= x << 17;
                d.push(x as u8);
            }
            x ^= x << 13;
            x ^= x >> 7;
            x ^= x << 17;
            let _ = lesen(&d);
        }
    }
}
