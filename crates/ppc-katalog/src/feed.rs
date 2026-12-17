// Co-Autor: OpenAI Codex
//! Preislisten der Distributoren einlesen (ShopPlan Kap. 07 „Importmodule“, A-25).
//!
//! Ein Format-Modul mit Konfiguration je Lieferant statt eines Programms je
//! Quelle: Trennzeichen, Dezimalzeichen, Zeichensatz und welche Spalte was
//! enthält, stehen als JSON in `einkauf.lieferant.format`. Später kommen
//! XML, JSON und EDIFACT PRICAT als weitere Formate dazu.
//!
//! Plausibilität (Kap. 07): fehlt ein Pflichtfeld, ist ein Bestand negativ,
//! eine Händlernummer doppelt, die Währung nicht EUR oder die Datei deutlich
//! kleiner als üblich, wird der **ganze Lauf** verworfen; der alte Stand gilt
//! weiter. Preissprünge prüft die Schutzregel je Artikel ([`ppc_preis::schutz`]).

use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};

use ppc_preis::Betrag;

/// Größte Datei und größte Zeilenzahl (Schutz vor Speicherüberlauf).
pub const MAX_BYTES: usize = 64 * 1024 * 1024;
pub const MAX_ZEILEN: usize = 200_000;
/// Höchstens so viele Fehler werden gemeldet.
pub const MAX_FEHLER: usize = 20;
/// Lauf verwerfen, wenn er weniger als diesen Anteil (Prozent) der Zeilen des
/// letzten übernommenen Laufs hat.
pub const MIN_ANTEIL_PROZENT: usize = 50;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Kodierung {
    #[default]
    Utf8,
    Windows1252,
}

/// Spaltennamen in der Kopfzeile.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Spalten {
    pub haendlernummer: String,
    pub ek_netto: String,
    pub bestand: String,
    #[serde(default)]
    pub gtin: Option<String>,
    #[serde(default)]
    pub mpn: Option<String>,
    #[serde(default)]
    pub bezeichnung: Option<String>,
    #[serde(default)]
    pub lieferzeit_tage: Option<String>,
    #[serde(default)]
    pub zuschlaege: Option<String>,
    #[serde(default)]
    pub waehrung: Option<String>,
}

/// Format einer CSV-Preisliste.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Format {
    #[serde(default = "semikolon")]
    pub trennzeichen: char,
    #[serde(default = "komma")]
    pub dezimal: char,
    #[serde(default)]
    pub kodierung: Kodierung,
    pub spalten: Spalten,
    /// Lieferzeit, wenn die Liste keine Spalte dafür hat.
    #[serde(default = "zwei")]
    pub standard_lieferzeit_tage: u32,
}

fn semikolon() -> char {
    ';'
}
fn komma() -> char {
    ','
}
fn zwei() -> u32 {
    2
}

/// Eine Zeile der Preisliste.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Zeile {
    pub haendlernummer: String,
    pub gtin: Option<String>,
    pub mpn: Option<String>,
    pub bezeichnung: String,
    pub ek_netto: Betrag,
    pub zuschlaege: Betrag,
    pub bestand: i32,
    pub lieferzeit_tage: i32,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Preisliste {
    pub sha256: [u8; 32],
    pub zeilen: Vec<Zeile>,
    /// Hinweise, die den Lauf nicht anhalten (z. B. ungültige GTIN verworfen).
    pub hinweise: Vec<String>,
}

/// Warum ein Lauf verworfen wird.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Verworfen {
    pub sha256: [u8; 32],
    pub gruende: Vec<String>,
}

impl Verworfen {
    pub fn text(&self) -> String {
        self.gruende.join("; ")
    }
}

const CP1252: [char; 32] = [
    '€', '\u{81}', '‚', 'ƒ', '„', '…', '†', '‡', 'ˆ', '‰', 'Š', '‹', 'Œ', '\u{8D}', 'Ž', '\u{8F}',
    '\u{90}', '‘', '’', '“', '”', '•', '–', '—', '˜', '™', 'š', '›', 'œ', '\u{9D}', 'ž', 'Ÿ',
];

fn dekodieren(b: &[u8], k: Kodierung) -> Result<String, String> {
    match k {
        Kodierung::Utf8 => {
            let b = b.strip_prefix(b"\xEF\xBB\xBF").unwrap_or(b);
            String::from_utf8(b.to_vec())
                .map_err(|e| format!("kein UTF-8 (Byte {})", e.utf8_error().valid_up_to()))
        }
        Kodierung::Windows1252 => Ok(b
            .iter()
            .map(|&c| match c {
                0x80..=0x9F => CP1252[usize::from(c - 0x80)],
                _ => char::from(c),
            })
            .collect()),
    }
}

/// Liest eine Preisliste. `letzte_zeilen`: Zeilen des letzten übernommenen Laufs.
pub fn einlesen(
    daten: &[u8],
    f: &Format,
    letzte_zeilen: Option<usize>,
) -> Result<Preisliste, Verworfen> {
    let sha256: [u8; 32] = Sha256::digest(daten).into();
    let weg = |g: Vec<String>| Verworfen { sha256, gruende: g };
    if daten.len() > MAX_BYTES {
        return Err(weg(vec![format!(
            "Datei größer als {} MiB",
            MAX_BYTES / 1024 / 1024
        )]));
    }
    if !f.trennzeichen.is_ascii() || f.trennzeichen == f.dezimal {
        return Err(weg(vec!["Format: Trennzeichen ungültig".into()]));
    }
    let text = dekodieren(daten, f.kodierung).map_err(|e| weg(vec![e]))?;
    let mut leser = csv::ReaderBuilder::new()
        .delimiter(f.trennzeichen as u8)
        .flexible(false)
        .trim(csv::Trim::All)
        .from_reader(text.as_bytes());
    let kopf = leser
        .headers()
        .map_err(|e| weg(vec![format!("Kopfzeile: {e}")]))?
        .clone();
    let index = |name: &str| kopf.iter().position(|h| h == name);
    let pflicht = |name: &String| index(name).ok_or_else(|| format!("Spalte {name:?} fehlt"));
    let s = &f.spalten;
    let (i_nr, i_ek, i_best) = match (
        pflicht(&s.haendlernummer),
        pflicht(&s.ek_netto),
        pflicht(&s.bestand),
    ) {
        (Ok(a), Ok(b), Ok(c)) => (a, b, c),
        (a, b, c) => {
            return Err(weg([a.err(), b.err(), c.err()]
                .into_iter()
                .flatten()
                .collect()));
        }
    };
    let opt = |o: &Option<String>| -> Result<Option<usize>, String> {
        match o {
            None => Ok(None),
            Some(n) => index(n)
                .map(Some)
                .ok_or_else(|| format!("Spalte {n:?} fehlt")),
        }
    };
    let mut fehler = Vec::new();
    let mut spalte = |o| {
        opt(o).unwrap_or_else(|e| {
            fehler.push(e);
            None
        })
    };
    let i_gtin = spalte(&s.gtin);
    let i_mpn = spalte(&s.mpn);
    let i_bez = spalte(&s.bezeichnung);
    let i_lz = spalte(&s.lieferzeit_tage);
    let i_zu = spalte(&s.zuschlaege);
    let i_wae = spalte(&s.waehrung);
    if !fehler.is_empty() {
        return Err(weg(fehler));
    }

    let mut zeilen = Vec::new();
    let mut hinweise = Vec::new();
    let mut gesehen = std::collections::HashSet::new();
    for (n, satz) in leser.records().enumerate() {
        let nr = n + 2; // Zeile in der Datei (1 = Kopf)
        if zeilen.len() >= MAX_ZEILEN {
            fehler.push(format!("mehr als {MAX_ZEILEN} Zeilen"));
            break;
        }
        if fehler.len() >= MAX_FEHLER {
            fehler.push("weitere Fehler nicht gezeigt".into());
            break;
        }
        let satz = match satz {
            Ok(s) => s,
            Err(e) => {
                fehler.push(format!("Zeile {nr}: {e}"));
                continue;
            }
        };
        let feld = |i: usize| satz.get(i).unwrap_or("");
        let feld_opt = |i: Option<usize>| i.map(feld).filter(|t| !t.is_empty());
        let haendlernummer = feld(i_nr).to_string();
        if haendlernummer.is_empty() || haendlernummer.chars().count() > 80 {
            fehler.push(format!("Zeile {nr}: Händlernummer fehlt oder zu lang"));
            continue;
        }
        if !gesehen.insert(haendlernummer.clone()) {
            fehler.push(format!(
                "Zeile {nr}: Händlernummer {haendlernummer} doppelt"
            ));
            continue;
        }
        if let Some(w) = feld_opt(i_wae)
            && w != "EUR"
        {
            fehler.push(format!("Zeile {nr}: Währung {w}, erwartet EUR"));
            continue;
        }
        let ek = match Betrag::lesen(feld(i_ek), f.dezimal) {
            Ok(b) if b.0 >= 0 => b,
            Ok(_) => {
                fehler.push(format!("Zeile {nr}: Einkaufspreis negativ"));
                continue;
            }
            Err(_) => {
                fehler.push(format!(
                    "Zeile {nr}: Einkaufspreis {:?} unlesbar",
                    feld(i_ek)
                ));
                continue;
            }
        };
        let zuschlaege = match feld_opt(i_zu).map(|t| Betrag::lesen(t, f.dezimal)) {
            None => Betrag(0),
            Some(Ok(b)) if b.0 >= 0 => b,
            Some(_) => {
                fehler.push(format!("Zeile {nr}: Zuschlag unlesbar oder negativ"));
                continue;
            }
        };
        let bestand = match feld(i_best).parse::<i64>() {
            Ok(b) if b < 0 => {
                fehler.push(format!("Zeile {nr}: negativer Lagerstand {b}"));
                continue;
            }
            Ok(b) => i32::try_from(b.min(1_000_000)).unwrap_or(1_000_000),
            Err(_) => {
                fehler.push(format!(
                    "Zeile {nr}: Lagerstand {:?} unlesbar",
                    feld(i_best)
                ));
                continue;
            }
        };
        let lieferzeit_tage = match feld_opt(i_lz).map(str::parse::<u32>) {
            None => f.standard_lieferzeit_tage,
            Some(Ok(t)) if t <= 365 => t,
            Some(_) => {
                fehler.push(format!("Zeile {nr}: Lieferzeit unlesbar"));
                continue;
            }
        };
        let gtin = match feld_opt(i_gtin) {
            Some(g) if ppc_cradipa::gtin_gueltig(g) => Some(g.to_string()),
            Some(g) => {
                hinweise.push(format!(
                    "Zeile {nr}: GTIN {g} ungültig, ohne GTIN übernommen"
                ));
                None
            }
            None => None,
        };
        let kurz = |t: Option<&str>, max: usize| t.map(|x| x.chars().take(max).collect::<String>());
        zeilen.push(Zeile {
            haendlernummer,
            gtin,
            mpn: kurz(feld_opt(i_mpn), 80),
            bezeichnung: kurz(feld_opt(i_bez), 500).unwrap_or_default(),
            ek_netto: ek,
            zuschlaege,
            bestand,
            lieferzeit_tage: i32::try_from(lieferzeit_tage).unwrap_or(365),
        });
    }
    if fehler.is_empty() && zeilen.is_empty() {
        fehler.push("Preisliste ohne Zeilen".into());
    }
    if let Some(l) = letzte_zeilen
        && fehler.is_empty()
        && zeilen.len() * 100 < l * MIN_ANTEIL_PROZENT
    {
        fehler.push(format!(
            "nur {} Zeilen statt zuletzt {l}: Datei deutlich kleiner als üblich",
            zeilen.len()
        ));
    }
    if fehler.is_empty() {
        Ok(Preisliste {
            sha256,
            zeilen,
            hinweise,
        })
    } else {
        Err(weg(fehler))
    }
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;

    pub(crate) fn format() -> Format {
        serde_json::from_value(serde_json::json!({
            "spalten": {
                "haendlernummer": "Artikelnr",
                "ek_netto": "EK",
                "bestand": "Lager",
                "gtin": "EAN",
                "mpn": "Herstellernr",
                "bezeichnung": "Bezeichnung",
                "lieferzeit_tage": "Lieferzeit",
                "waehrung": "Waehrung"
            }
        }))
        .unwrap()
    }

    const KOPF: &str = "Artikelnr;EAN;Herstellernr;Bezeichnung;EK;Waehrung;Lager;Lieferzeit\n";

    #[test]
    // CSV-01 · Distributorprofil
    fn vorlage() {
        assert!(
            einlesen(
                include_bytes!("../../../docs/vorlagen/preisliste-v1.csv"),
                &format(),
                None
            )
            .is_ok()
        );
    }

    #[test]
    fn gute_liste() {
        let d = format!(
            "{KOPF}D-1;4043619838691;21KS0012GE;ThinkPad T14;1.049,90;EUR;12;1\nD-2;123;X;\"Kabel; 2 m\";3,1234;EUR;0;\n"
        );
        let p = einlesen(d.as_bytes(), &format(), None).unwrap();
        assert_eq!(p.zeilen.len(), 2);
        assert_eq!(p.zeilen[0].ek_netto, Betrag(10_499_000));
        assert_eq!(p.zeilen[1].bezeichnung, "Kabel; 2 m");
        assert_eq!(p.zeilen[1].gtin, None);
        assert_eq!(p.zeilen[1].lieferzeit_tage, 2);
        assert_eq!(p.hinweise.len(), 1);
    }

    #[test]
    fn ganzer_lauf_verworfen() {
        for (zeile, grund) in [
            ("D-1;;;x;10;EUR;-1;1", "negativer Lagerstand"),
            ("D-1;;;x;;EUR;1;1", "unlesbar"),
            ("D-1;;;x;10;USD;1;1", "Währung"),
            (";;;x;10;EUR;1;1", "Händlernummer fehlt"),
            ("D-1;;;x;10;EUR;1;1\nD-1;;;y;10;EUR;1;1", "doppelt"),
            ("D-1;;;x;10;EUR;1", "Zeile 2"),
        ] {
            let d = format!("{KOPF}{zeile}\n");
            let v = einlesen(d.as_bytes(), &format(), None).unwrap_err();
            assert!(v.text().contains(grund), "{zeile}: {}", v.text());
        }
        let v = einlesen(b"Nr;Preis\n1;2\n", &format(), None).unwrap_err();
        assert!(v.text().contains("\"Artikelnr\" fehlt"), "{}", v.text());
        assert!(einlesen(KOPF.as_bytes(), &format(), None).is_err());
    }

    #[test]
    fn datei_deutlich_kleiner() {
        let d = format!("{KOPF}D-1;;;x;10;EUR;1;1\n");
        assert!(einlesen(d.as_bytes(), &format(), Some(2)).is_ok());
        let v = einlesen(d.as_bytes(), &format(), Some(3)).unwrap_err();
        assert!(v.text().contains("deutlich kleiner"));
    }

    #[test]
    fn windows_1252() {
        let mut f = format();
        f.kodierung = Kodierung::Windows1252;
        let mut d = KOPF.as_bytes().to_vec();
        d.extend_from_slice(b"D-1;;;Geh\xe4use 80 \x80;10;EUR;1;1\n");
        let p = einlesen(&d, &f, None).unwrap();
        assert_eq!(p.zeilen[0].bezeichnung, "Gehäuse 80 €");
        // Dieselben Bytes als UTF-8: verworfen.
        assert!(einlesen(&d, &format(), None).is_err());
    }
}
