//! `ppc-kompat`: Kompatibilitätsprüfung von PPCShop (ShopPlan Kap. 07
//! „Kompatibilitätsprüfung“, Kap. 05 Schema `katalog`, SV-11, KOM-01, KOM-02).
//!
//! * [`vorlage`]: Merkmalsvorlagen je Kategorie (SV-11). Merkmale eines
//!   Artikels werden gegen die Vorlage geprüft, bevor sie gespeichert werden;
//!   unbekannte Merkmale, falsche Typen und unerlaubte Werte werden
//!   abgewiesen.
//! * [`pruefen`]: die Regel-Engine. Sie prüft eine Menge von Teilen (zwei
//!   Artikel auf der Produktseite, einen Warenkorb, ein Paket) und liefert je
//!   Regel einen [`Befund`] mit „passt“, „passt nicht“ oder „unbekannt“ und
//!   einer Begründung. Fehlt ein Merkmal, heißt das Ergebnis „unbekannt“, nie
//!   „passt“.
//!
//! Die Regeln stehen im Code (versioniert als [`REGELWERK`]) und nicht in der
//! Datenbank: So sind sie getestet und im Release signiert. Später darf eine
//! lokale KI Kompatibilität **vorschlagen**; entscheiden tut immer diese
//! Engine (Kap. 07 „Später“).

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

/// Version des Regelwerks; steht in jedem Bericht.
pub const REGELWERK: &str = "kompat-1";

/// Grundlast für Mainboard, Laufwerke und Lüfter bei der Netzteilregel (W).
pub const GRUNDLAST_W: i64 = 75;
/// Empfohlene Reserve des Netzteils über dem Bedarf (Prozent).
pub const NETZTEIL_RESERVE_PROZENT: i64 = 20;

/// Wert eines Merkmals. In JSON: Text, Zahl, Liste von Texten oder Wahrheitswert.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(untagged)]
pub enum Wert {
    JaNein(bool),
    Zahl(i64),
    Text(String),
    Liste(Vec<String>),
}

/// Merkmale eines Artikels.
pub type Merkmale = BTreeMap<String, Wert>;

/// Kategorien mit Merkmalsvorlage.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Kategorie {
    Cpu,
    Mainboard,
    Arbeitsspeicher,
    Gehaeuse,
    Netzteil,
    Grafikkarte,
    Ssd,
    Festplatte,
    Notebook,
    Pc,
    Monitor,
    Dockingstation,
    Peripherie,
    Software,
}

impl Kategorie {
    pub const ALLE: [Kategorie; 14] = [
        Kategorie::Cpu,
        Kategorie::Mainboard,
        Kategorie::Arbeitsspeicher,
        Kategorie::Gehaeuse,
        Kategorie::Netzteil,
        Kategorie::Grafikkarte,
        Kategorie::Ssd,
        Kategorie::Festplatte,
        Kategorie::Notebook,
        Kategorie::Pc,
        Kategorie::Monitor,
        Kategorie::Dockingstation,
        Kategorie::Peripherie,
        Kategorie::Software,
    ];

    pub fn als_text(self) -> &'static str {
        match self {
            Self::Cpu => "cpu",
            Self::Mainboard => "mainboard",
            Self::Arbeitsspeicher => "arbeitsspeicher",
            Self::Gehaeuse => "gehaeuse",
            Self::Netzteil => "netzteil",
            Self::Grafikkarte => "grafikkarte",
            Self::Ssd => "ssd",
            Self::Festplatte => "festplatte",
            Self::Notebook => "notebook",
            Self::Pc => "pc",
            Self::Monitor => "monitor",
            Self::Dockingstation => "dockingstation",
            Self::Peripherie => "peripherie",
            Self::Software => "software",
        }
    }

    pub fn aus_text(t: &str) -> Option<Kategorie> {
        Kategorie::ALLE.into_iter().find(|k| k.als_text() == t)
    }

    /// Geräte, die Anschlüsse bereitstellen und ein Betriebssystem haben.
    fn ist_rechner(self) -> bool {
        matches!(self, Self::Notebook | Self::Pc)
    }
}

/// Typ eines Merkmals.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Art {
    Text,
    Zahl,
    Liste,
    JaNein,
}

/// Definition eines Merkmals in einer Vorlage.
#[derive(Debug, Clone, Copy)]
pub struct Def {
    pub name: &'static str,
    pub art: Art,
    pub pflicht: bool,
    /// Erlaubte Werte (bei Text und Liste); leer = frei.
    pub erlaubt: &'static [&'static str],
    pub einheit: &'static str,
}

const SPEICHERTYPEN: &[&str] = &["DDR3", "DDR4", "DDR5", "LPDDR4X", "LPDDR5", "LPDDR5X"];
const SPEICHERBAUFORM: &[&str] = &["DIMM", "SO-DIMM", "CAMM2", "verlötet"];
const FORMFAKTOREN: &[&str] = &["E-ATX", "ATX", "mATX", "Mini-ITX"];
/// Anschlussarten (Kap. 07: USB-C, Thunderbolt, DisplayPort und weitere).
pub const ANSCHLUESSE: &[&str] = &[
    "USB-A",
    "USB-C",
    "Thunderbolt 3",
    "Thunderbolt 4",
    "Thunderbolt 5",
    "DisplayPort",
    "Mini-DisplayPort",
    "HDMI",
    "DVI",
    "VGA",
    "LAN",
    "Bluetooth",
    "Klinke",
];
const BETRIEBSSYSTEME: &[&str] = &[
    "Windows 11",
    "Windows 10",
    "Windows Server 2025",
    "Windows Server 2022",
    "macOS",
    "Linux",
    "ChromeOS",
];
const BAUFORM_LAUFWERK: &[&str] = &["M.2", "2.5", "3.5"];

const fn d(name: &'static str, art: Art, pflicht: bool) -> Def {
    Def {
        name,
        art,
        pflicht,
        erlaubt: &[],
        einheit: "",
    }
}

const fn w(name: &'static str, art: Art, pflicht: bool, erlaubt: &'static [&'static str]) -> Def {
    Def {
        name,
        art,
        pflicht,
        erlaubt,
        einheit: "",
    }
}

const fn e(name: &'static str, pflicht: bool, einheit: &'static str) -> Def {
    Def {
        name,
        art: Art::Zahl,
        pflicht,
        erlaubt: &[],
        einheit,
    }
}

/// Merkmalsvorlage einer Kategorie (SV-11).
pub fn vorlage(k: Kategorie) -> &'static [Def] {
    use Art::*;
    match k {
        Kategorie::Cpu => {
            const V: &[Def] = &[
                d("sockel", Text, true),
                e("leistungsbedarf_w", true, "W"),
                w("speichertypen", Liste, false, SPEICHERTYPEN),
            ];
            V
        }
        Kategorie::Mainboard => {
            const V: &[Def] = &[
                d("sockel", Text, true),
                w("speichertypen", Liste, true, SPEICHERTYPEN),
                w("speicherbauform", Text, true, SPEICHERBAUFORM),
                e("speichertakt_max", false, "MT/s"),
                e("speicherslots", true, "Stück"),
                e("speicher_max_gb", false, "GB"),
                w("formfaktor", Text, true, FORMFAKTOREN),
                e("m2_slots", false, "Stück"),
                e("sata_anschluesse", false, "Stück"),
                w("anschluesse", Liste, false, ANSCHLUESSE),
            ];
            V
        }
        Kategorie::Arbeitsspeicher => {
            const V: &[Def] = &[
                w("speichertyp", Text, true, SPEICHERTYPEN),
                w("speicherbauform", Text, true, SPEICHERBAUFORM),
                e("speichertakt", true, "MT/s"),
                e("module", true, "Stück je Packung"),
                e("kapazitaet_gb", true, "GB je Packung"),
            ];
            V
        }
        Kategorie::Gehaeuse => {
            const V: &[Def] = &[
                w("formfaktoren", Liste, true, FORMFAKTOREN),
                e("schaechte_25", false, "Stück"),
                e("schaechte_35", false, "Stück"),
                e("gpu_laenge_max_mm", false, "mm"),
            ];
            V
        }
        Kategorie::Netzteil => {
            const V: &[Def] = &[e("leistung_w", true, "W")];
            V
        }
        Kategorie::Grafikkarte => {
            const V: &[Def] = &[
                e("leistungsbedarf_w", true, "W"),
                e("laenge_mm", false, "mm"),
                w("anschluesse", Liste, false, ANSCHLUESSE),
            ];
            V
        }
        Kategorie::Ssd | Kategorie::Festplatte => {
            const V: &[Def] = &[
                w("bauform", Text, true, BAUFORM_LAUFWERK),
                d("schnittstelle", Text, false),
            ];
            V
        }
        Kategorie::Notebook | Kategorie::Pc => {
            const V: &[Def] = &[
                w("anschluesse", Liste, true, ANSCHLUESSE),
                w("betriebssystem", Text, true, BETRIEBSSYSTEME),
                w("speichertypen", Liste, false, SPEICHERTYPEN),
                w("speicherbauform", Text, false, SPEICHERBAUFORM),
                e("speicherslots", false, "Stück"),
                e("speichertakt_max", false, "MT/s"),
            ];
            V
        }
        Kategorie::Monitor => {
            const V: &[Def] = &[w("anschluesse", Liste, true, ANSCHLUESSE)];
            V
        }
        Kategorie::Dockingstation => {
            const V: &[Def] = &[
                w("anschluss_host", Text, true, ANSCHLUESSE),
                w("anschluesse", Liste, true, ANSCHLUESSE),
                w("betriebssysteme", Liste, false, BETRIEBSSYSTEME),
            ];
            V
        }
        Kategorie::Peripherie => {
            const V: &[Def] = &[
                w("anschluss_host", Text, true, ANSCHLUESSE),
                w("betriebssysteme", Liste, false, BETRIEBSSYSTEME),
            ];
            V
        }
        Kategorie::Software => {
            const V: &[Def] = &[w("betriebssysteme", Liste, true, BETRIEBSSYSTEME)];
            V
        }
    }
}

/// Prüft Merkmale gegen die Vorlage der Kategorie. Fehler als Liste von Sätzen.
pub fn merkmale_pruefen(k: Kategorie, m: &Merkmale) -> Result<(), Vec<String>> {
    let v = vorlage(k);
    let mut f = Vec::new();
    for (name, wert) in m {
        let Some(def) = v.iter().find(|d| d.name == name) else {
            f.push(format!(
                "Merkmal {name} gibt es in der Vorlage {} nicht",
                k.als_text()
            ));
            continue;
        };
        let typ_ok = matches!(
            (def.art, wert),
            (Art::Text, Wert::Text(_))
                | (Art::Zahl, Wert::Zahl(_))
                | (Art::Liste, Wert::Liste(_))
                | (Art::JaNein, Wert::JaNein(_))
        );
        if !typ_ok {
            f.push(format!("Merkmal {name} hat den falschen Typ"));
            continue;
        }
        let werte: Vec<&String> = match wert {
            Wert::Text(t) => vec![t],
            Wert::Liste(l) => l.iter().collect(),
            _ => Vec::new(),
        };
        for t in werte {
            if t.is_empty() || t.chars().count() > 80 {
                f.push(format!(
                    "Merkmal {name}: Wert leer oder länger als 80 Zeichen"
                ));
            } else if !def.erlaubt.is_empty() && !def.erlaubt.contains(&t.as_str()) {
                f.push(format!("Merkmal {name}: Wert „{t}“ nicht erlaubt"));
            }
        }
        if let Wert::Zahl(z) = wert
            && !(0..=1_000_000).contains(z)
        {
            f.push(format!("Merkmal {name}: Zahl außerhalb 0 bis 1 000 000"));
        }
    }
    for def in v.iter().filter(|d| d.pflicht) {
        if !m.contains_key(def.name) {
            f.push(format!("Pflichtmerkmal {} fehlt", def.name));
        }
    }
    if f.is_empty() { Ok(()) } else { Err(f) }
}

/// Ein Teil in einer Prüfung.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Teil {
    pub artikelnummer: String,
    pub kategorie: Kategorie,
    pub merkmale: Merkmale,
    pub menge: u32,
}

impl Teil {
    fn text(&self, n: &str) -> Option<&str> {
        match self.merkmale.get(n) {
            Some(Wert::Text(t)) => Some(t),
            _ => None,
        }
    }

    fn zahl(&self, n: &str) -> Option<i64> {
        match self.merkmale.get(n) {
            Some(Wert::Zahl(z)) => Some(*z),
            _ => None,
        }
    }

    fn liste(&self, n: &str) -> Option<&[String]> {
        match self.merkmale.get(n) {
            Some(Wert::Liste(l)) => Some(l),
            _ => None,
        }
    }
}

/// Ergebnis einer Regel oder einer ganzen Prüfung.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Ergebnis {
    Passt,
    Unbekannt,
    PasstNicht,
}

impl Ergebnis {
    /// Anzeige wie im Plan.
    pub fn text(self) -> &'static str {
        match self {
            Self::Passt => "passt",
            Self::Unbekannt => "unbekannt",
            Self::PasstNicht => "passt nicht",
        }
    }
}

/// Befund einer Regel.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Befund {
    /// Kurzname der Regel, z. B. `sockel`.
    pub regel: String,
    pub artikel: Vec<String>,
    pub ergebnis: Ergebnis,
    pub begruendung: String,
}

/// Bericht über eine Menge von Teilen.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Bericht {
    pub regelwerk: String,
    /// Schlechtestes Ergebnis aller Befunde; ohne Befunde „passt“.
    pub ergebnis: Ergebnis,
    pub befunde: Vec<Befund>,
}

impl Bericht {
    /// Mindestens eine Regel verbindet die Teile.
    pub fn hat_bezug(&self) -> bool {
        !self.befunde.is_empty()
    }

    /// Warnung für Warenkorb und Paket-Editor (KOM-01): nur „passt nicht“.
    pub fn warnungen(&self) -> Vec<&Befund> {
        self.befunde
            .iter()
            .filter(|b| b.ergebnis == Ergebnis::PasstNicht)
            .collect()
    }
}

struct Sammler {
    befunde: Vec<Befund>,
}

impl Sammler {
    fn add(&mut self, regel: &str, teile: &[&Teil], ergebnis: Ergebnis, begruendung: String) {
        self.befunde.push(Befund {
            regel: regel.into(),
            artikel: teile.iter().map(|t| t.artikelnummer.clone()).collect(),
            ergebnis,
            begruendung,
        });
    }

    fn unbekannt(&mut self, regel: &str, teile: &[&Teil], fehlt: &str) {
        self.add(
            regel,
            teile,
            Ergebnis::Unbekannt,
            format!("Merkmal {fehlt} fehlt, Kompatibilität nicht prüfbar"),
        );
    }
}

/// Bietet ein Anschluss `bietet`, was `braucht` verlangt? Thunderbolt-Buchsen
/// sind auch USB-C-Buchsen; eine neuere Thunderbolt-Version erfüllt eine ältere.
pub fn anschluss_erfuellt(bietet: &str, braucht: &str) -> bool {
    let tb = |s: &str| match s {
        "Thunderbolt 3" => Some(3),
        "Thunderbolt 4" => Some(4),
        "Thunderbolt 5" => Some(5),
        _ => None,
    };
    if bietet == braucht {
        return true;
    }
    match (tb(bietet), tb(braucht)) {
        (Some(b), Some(v)) => b >= v,
        (Some(_), None) => braucht == "USB-C",
        _ => bietet == "Mini-DisplayPort" && braucht == "DisplayPort",
    }
}

fn von<'a>(teile: &'a [Teil], k: &[Kategorie]) -> Vec<&'a Teil> {
    teile.iter().filter(|t| k.contains(&t.kategorie)).collect()
}

/// Prüft eine Menge von Teilen (Produktseite: zwei Artikel; Warenkorb,
/// Paket-Editor, MCP `kompatibilitaet_pruefen`: alle Teile).
pub fn pruefen(teile: &[Teil]) -> Bericht {
    let mut s = Sammler {
        befunde: Vec::new(),
    };
    let cpus = von(teile, &[Kategorie::Cpu]);
    let boards = von(teile, &[Kategorie::Mainboard]);
    let rams = von(teile, &[Kategorie::Arbeitsspeicher]);
    let gehaeuse = von(teile, &[Kategorie::Gehaeuse]);
    let netzteile = von(teile, &[Kategorie::Netzteil]);
    let gpus = von(teile, &[Kategorie::Grafikkarte]);
    let laufwerke = von(teile, &[Kategorie::Ssd, Kategorie::Festplatte]);
    let rechner: Vec<&Teil> = teile.iter().filter(|t| t.kategorie.ist_rechner()).collect();

    // Sockel: CPU ↔ Mainboard.
    for c in &cpus {
        for b in &boards {
            match (c.text("sockel"), b.text("sockel")) {
                (Some(x), Some(y)) if x == y => {
                    s.add(
                        "sockel",
                        &[c, b],
                        Ergebnis::Passt,
                        format!("Sockel {x} passt"),
                    );
                }
                (Some(x), Some(y)) => s.add(
                    "sockel",
                    &[c, b],
                    Ergebnis::PasstNicht,
                    format!("CPU hat Sockel {x}, das Mainboard {y}"),
                ),
                _ => s.unbekannt("sockel", &[c, b], "sockel"),
            }
        }
    }

    // Arbeitsspeicher ↔ Mainboard bzw. Rechner (Typ, Bauform, Takt).
    let speicher_hosts: Vec<&Teil> = boards
        .iter()
        .copied()
        .chain(
            rechner
                .iter()
                .copied()
                .filter(|r| r.liste("speichertypen").is_some()),
        )
        .collect();
    for r in &rams {
        for h in &speicher_hosts {
            match (r.text("speichertyp"), h.liste("speichertypen")) {
                (Some(t), Some(l)) if l.iter().any(|x| x == t) => s.add(
                    "speichertyp",
                    &[r, h],
                    Ergebnis::Passt,
                    format!("Speichertyp {t} wird unterstützt"),
                ),
                (Some(t), Some(l)) => s.add(
                    "speichertyp",
                    &[r, h],
                    Ergebnis::PasstNicht,
                    format!(
                        "Arbeitsspeicher ist {t}, unterstützt wird nur {}",
                        l.join(", ")
                    ),
                ),
                (None, _) => s.unbekannt("speichertyp", &[r, h], "speichertyp"),
                (_, None) => s.unbekannt("speichertyp", &[r, h], "speichertypen"),
            }
            match (r.text("speicherbauform"), h.text("speicherbauform")) {
                (Some(x), Some(y)) if x == y => s.add(
                    "speicherbauform",
                    &[r, h],
                    Ergebnis::Passt,
                    format!("Bauform {x} passt"),
                ),
                (Some(x), Some(y)) => s.add(
                    "speicherbauform",
                    &[r, h],
                    Ergebnis::PasstNicht,
                    format!("Arbeitsspeicher ist {x}, Steckplätze sind {y}"),
                ),
                _ => s.unbekannt("speicherbauform", &[r, h], "speicherbauform"),
            }
            if let (Some(takt), Some(max)) = (r.zahl("speichertakt"), h.zahl("speichertakt_max"))
                && takt > max
            {
                s.add(
                    "speichertakt",
                    &[r, h],
                    Ergebnis::Passt,
                    format!("läuft, aber nur mit höchstens {max} MT/s statt {takt} MT/s"),
                );
            }
        }
    }
    // Steckplätze: alle Module zusammen gegen jeden Host.
    if !rams.is_empty() {
        let module: Option<i64> = rams
            .iter()
            .map(|r| r.zahl("module").map(|m| m * i64::from(r.menge)))
            .sum();
        for h in &speicher_hosts {
            let mut beteiligt: Vec<&Teil> = rams.clone();
            beteiligt.push(h);
            match (module, h.zahl("speicherslots")) {
                (Some(m), Some(slots)) if m <= slots => s.add(
                    "speicherslots",
                    &beteiligt,
                    Ergebnis::Passt,
                    format!("{m} Module für {slots} Steckplätze"),
                ),
                (Some(m), Some(slots)) => s.add(
                    "speicherslots",
                    &beteiligt,
                    Ergebnis::PasstNicht,
                    format!("{m} Module, aber nur {slots} Steckplätze"),
                ),
                (None, _) => s.unbekannt("speicherslots", &beteiligt, "module"),
                (_, None) => s.unbekannt("speicherslots", &beteiligt, "speicherslots"),
            }
            if let (Some(max), Some(gb)) = (
                h.zahl("speicher_max_gb"),
                rams.iter()
                    .map(|r| r.zahl("kapazitaet_gb").map(|g| g * i64::from(r.menge)))
                    .sum::<Option<i64>>(),
            ) && gb > max
            {
                s.add(
                    "speicher_max",
                    &beteiligt,
                    Ergebnis::PasstNicht,
                    format!("{gb} GB Arbeitsspeicher, unterstützt werden höchstens {max} GB"),
                );
            }
        }
    }

    // Formfaktor: Mainboard ↔ Gehäuse.
    for b in &boards {
        for g in &gehaeuse {
            match (b.text("formfaktor"), g.liste("formfaktoren")) {
                (Some(f), Some(l)) if l.iter().any(|x| x == f) => s.add(
                    "formfaktor",
                    &[b, g],
                    Ergebnis::Passt,
                    format!("Formfaktor {f} passt ins Gehäuse"),
                ),
                (Some(f), Some(l)) => s.add(
                    "formfaktor",
                    &[b, g],
                    Ergebnis::PasstNicht,
                    format!("Mainboard ist {f}, das Gehäuse nimmt {}", l.join(", ")),
                ),
                (None, _) => s.unbekannt("formfaktor", &[b, g], "formfaktor"),
                (_, None) => s.unbekannt("formfaktor", &[b, g], "formfaktoren"),
            }
        }
    }

    // Grafikkartenlänge ↔ Gehäuse.
    for k in &gpus {
        for g in &gehaeuse {
            if let (Some(l), Some(max)) = (k.zahl("laenge_mm"), g.zahl("gpu_laenge_max_mm")) {
                let (e, t) = if l <= max {
                    (
                        Ergebnis::Passt,
                        format!("Grafikkarte {l} mm, Platz für {max} mm"),
                    )
                } else {
                    (
                        Ergebnis::PasstNicht,
                        format!("Grafikkarte ist {l} mm lang, das Gehäuse fasst {max} mm"),
                    )
                };
                s.add("gpu_laenge", &[k, g], e, t);
            }
        }
    }

    // Netzteilleistung: Summe der Verbraucher plus Grundlast.
    let verbraucher: Vec<&Teil> = cpus.iter().chain(gpus.iter()).copied().collect();
    if !verbraucher.is_empty() {
        let bedarf: Option<i64> = verbraucher
            .iter()
            .map(|t| t.zahl("leistungsbedarf_w").map(|w| w * i64::from(t.menge)))
            .sum();
        for n in &netzteile {
            let mut beteiligt = verbraucher.clone();
            beteiligt.push(n);
            match (bedarf, n.zahl("leistung_w")) {
                (Some(b), Some(l)) => {
                    let gesamt = b + GRUNDLAST_W;
                    let empfohlen = (gesamt * (100 + NETZTEIL_RESERVE_PROZENT) + 99) / 100;
                    if l < gesamt {
                        s.add(
                            "netzteil",
                            &beteiligt,
                            Ergebnis::PasstNicht,
                            format!("Bedarf {gesamt} W (mit {GRUNDLAST_W} W Grundlast), Netzteil nur {l} W"),
                        );
                    } else if l < empfohlen {
                        s.add(
                            "netzteil",
                            &beteiligt,
                            Ergebnis::Passt,
                            format!("reicht knapp: Bedarf {gesamt} W, empfohlen ab {empfohlen} W, Netzteil {l} W"),
                        );
                    } else {
                        s.add(
                            "netzteil",
                            &beteiligt,
                            Ergebnis::Passt,
                            format!("Netzteil {l} W für {gesamt} W Bedarf"),
                        );
                    }
                }
                (None, _) => s.unbekannt("netzteil", &beteiligt, "leistungsbedarf_w"),
                (_, None) => s.unbekannt("netzteil", &beteiligt, "leistung_w"),
            }
        }
    }

    // Laufwerksschächte (Gehäuse) und M.2-Steckplätze (Mainboard).
    let anzahl = |bauform: &str| -> (i64, Vec<&Teil>) {
        let t: Vec<&Teil> = laufwerke
            .iter()
            .copied()
            .filter(|l| l.text("bauform") == Some(bauform))
            .collect();
        (t.iter().map(|l| i64::from(l.menge)).sum(), t)
    };
    for (bauform, merkmal, host) in [
        ("2.5", "schaechte_25", &gehaeuse),
        ("3.5", "schaechte_35", &gehaeuse),
        ("M.2", "m2_slots", &boards),
    ] {
        let (n, t) = anzahl(bauform);
        if n == 0 {
            continue;
        }
        for h in host.iter() {
            let mut beteiligt = t.clone();
            beteiligt.push(h);
            match h.zahl(merkmal) {
                Some(frei) if n <= frei => s.add(
                    "laufwerke",
                    &beteiligt,
                    Ergebnis::Passt,
                    format!("{n} Laufwerke {bauform} für {frei} Plätze"),
                ),
                Some(frei) => s.add(
                    "laufwerke",
                    &beteiligt,
                    Ergebnis::PasstNicht,
                    format!("{n} Laufwerke {bauform}, aber nur {frei} Plätze"),
                ),
                None => s.unbekannt("laufwerke", &beteiligt, merkmal),
            }
        }
    }

    // Anschlüsse: Peripherie und Dockingstation brauchen ihren Host-Anschluss
    // an einem Rechner (Peripherie auch an einer Dockingstation); ein Monitor
    // braucht mindestens einen seiner Eingänge an Rechner, Grafikkarte oder
    // Dockingstation.
    let docks = von(teile, &[Kategorie::Dockingstation]);
    for t in teile.iter().filter(|t| {
        matches!(
            t.kategorie,
            Kategorie::Peripherie | Kategorie::Dockingstation | Kategorie::Monitor
        )
    }) {
        let hosts: Vec<&Teil> = match t.kategorie {
            Kategorie::Peripherie => rechner.iter().chain(docks.iter()).copied().collect(),
            Kategorie::Dockingstation => rechner.clone(),
            _ => rechner
                .iter()
                .chain(gpus.iter())
                .chain(docks.iter())
                .copied()
                .collect(),
        };
        for h in hosts {
            let gebraucht: Option<Vec<String>> = match t.kategorie {
                Kategorie::Monitor => t.liste("anschluesse").map(<[String]>::to_vec),
                _ => t.text("anschluss_host").map(|a| vec![a.to_string()]),
            };
            let Some(gebraucht) = gebraucht else {
                s.unbekannt("anschluss", &[t, h], "anschluss_host");
                continue;
            };
            let Some(bietet) = h.liste("anschluesse") else {
                s.unbekannt("anschluss", &[t, h], "anschluesse");
                continue;
            };
            let treffer = gebraucht
                .iter()
                .find(|g| bietet.iter().any(|b| anschluss_erfuellt(b, g)));
            match treffer {
                Some(a) => s.add(
                    "anschluss",
                    &[t, h],
                    Ergebnis::Passt,
                    format!("verbindbar über {a}"),
                ),
                None => s.add(
                    "anschluss",
                    &[t, h],
                    Ergebnis::PasstNicht,
                    format!(
                        "braucht {}, vorhanden ist nur {}",
                        gebraucht.join(" oder "),
                        bietet.join(", ")
                    ),
                ),
            }
        }
    }

    // Betriebssystem: Software, Peripherie und Dockingstation ↔ Rechner.
    for t in teile.iter().filter(|t| {
        matches!(
            t.kategorie,
            Kategorie::Software | Kategorie::Peripherie | Kategorie::Dockingstation
        )
    }) {
        let Some(l) = t.liste("betriebssysteme") else {
            continue; // bei Peripherie freiwillig: ohne Angabe keine Aussage
        };
        for r in &rechner {
            match r.text("betriebssystem") {
                Some(bs) if l.iter().any(|x| x == bs) => s.add(
                    "betriebssystem",
                    &[t, r],
                    Ergebnis::Passt,
                    format!("läuft unter {bs}"),
                ),
                Some(bs) => s.add(
                    "betriebssystem",
                    &[t, r],
                    Ergebnis::PasstNicht,
                    format!("unterstützt {}, das Gerät hat {bs}", l.join(", ")),
                ),
                None => s.unbekannt("betriebssystem", &[t, r], "betriebssystem"),
            }
        }
    }

    let ergebnis = s
        .befunde
        .iter()
        .map(|b| b.ergebnis)
        .max()
        .unwrap_or(Ergebnis::Passt);
    Bericht {
        regelwerk: REGELWERK.into(),
        ergebnis,
        befunde: s.befunde,
    }
}

/// Produktseite und Zubehörvorschlag (KOM-02): passt `b` sicher zu `a`?
/// Nur „passt“ mit mindestens einer verbindenden Regel zählt; „unbekannt“
/// wird nie als passend angeboten.
pub fn passt_sicher(a: &Teil, b: &Teil) -> bool {
    let r = pruefen(&[a.clone(), b.clone()]);
    r.hat_bezug() && r.ergebnis == Ergebnis::Passt
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn teil(nr: &str, k: Kategorie, m: serde_json::Value) -> Teil {
        let merkmale: Merkmale = serde_json::from_value(m).unwrap();
        merkmale_pruefen(k, &merkmale).unwrap();
        Teil {
            artikelnummer: nr.into(),
            kategorie: k,
            merkmale,
            menge: 1,
        }
    }

    fn board_ddr5() -> Teil {
        teil(
            "A-000010",
            Kategorie::Mainboard,
            json!({"sockel": "AM5", "speichertypen": ["DDR5"], "speicherbauform": "DIMM",
                   "speichertakt_max": 6000, "speicherslots": 4, "speicher_max_gb": 192,
                   "formfaktor": "ATX", "m2_slots": 2}),
        )
    }

    fn ram(nr: &str, typ: &str, takt: i64, module: i64) -> Teil {
        teil(
            nr,
            Kategorie::Arbeitsspeicher,
            json!({"speichertyp": typ, "speicherbauform": "DIMM", "speichertakt": takt,
                   "module": module, "kapazitaet_gb": 32}),
        )
    }

    #[test]
    fn kom_01_ddr4_auf_ddr5_board_passt_nicht() {
        let r = pruefen(&[board_ddr5(), ram("A-000020", "DDR4", 3200, 2)]);
        assert_eq!(r.ergebnis, Ergebnis::PasstNicht);
        let w = r.warnungen();
        assert_eq!(w.len(), 1);
        assert_eq!(w[0].regel, "speichertyp");
        assert!(w[0].begruendung.contains("DDR4"), "{}", w[0].begruendung);
        assert_eq!(r.regelwerk, REGELWERK);
    }

    #[test]
    fn passender_speicher_und_takt_hinweis() {
        let r = pruefen(&[board_ddr5(), ram("A-000021", "DDR5", 6400, 2)]);
        assert_eq!(r.ergebnis, Ergebnis::Passt);
        assert!(
            r.befunde
                .iter()
                .any(|b| b.regel == "speichertakt" && b.begruendung.contains("6000 MT/s"))
        );
    }

    #[test]
    fn zu_viele_module() {
        let mut r1 = ram("A-000022", "DDR5", 5600, 4);
        r1.menge = 2;
        let r = pruefen(&[board_ddr5(), r1]);
        assert_eq!(r.ergebnis, Ergebnis::PasstNicht);
        assert!(r.warnungen().iter().any(|b| b.regel == "speicherslots"));
    }

    #[test]
    fn sockel_und_unbekannt() {
        let cpu = teil(
            "A-000030",
            Kategorie::Cpu,
            json!({"sockel": "LGA1851", "leistungsbedarf_w": 125}),
        );
        let r = pruefen(&[cpu.clone(), board_ddr5()]);
        assert_eq!(r.ergebnis, Ergebnis::PasstNicht);
        assert!(r.warnungen()[0].begruendung.contains("LGA1851"));
        // Fehlt ein Pflichtmerkmal (alter Datensatz), heißt es „unbekannt“, nie „passt“.
        let mut b = board_ddr5();
        b.merkmale.remove("sockel");
        let r = pruefen(&[cpu, b]);
        assert_eq!(r.ergebnis, Ergebnis::Unbekannt);
    }

    #[test]
    fn formfaktor_netzteil_laufwerke() {
        let g = teil(
            "A-000040",
            Kategorie::Gehaeuse,
            json!({"formfaktoren": ["mATX", "Mini-ITX"],
            "schaechte_25": 1, "gpu_laenge_max_mm": 300}),
        );
        let gpu = teil(
            "A-000041",
            Kategorie::Grafikkarte,
            json!({"leistungsbedarf_w": 320, "laenge_mm": 320}),
        );
        let cpu = teil(
            "A-000042",
            Kategorie::Cpu,
            json!({"sockel": "AM5", "leistungsbedarf_w": 120}),
        );
        let nt = teil("A-000043", Kategorie::Netzteil, json!({"leistung_w": 550}));
        let mut ssd = teil("A-000044", Kategorie::Ssd, json!({"bauform": "2.5"}));
        ssd.menge = 2;
        let r = pruefen(&[board_ddr5(), g, gpu, cpu, nt, ssd]);
        let regeln: Vec<&str> = r.warnungen().iter().map(|b| b.regel.as_str()).collect();
        assert!(regeln.contains(&"formfaktor"));
        assert!(regeln.contains(&"gpu_laenge"));
        assert!(regeln.contains(&"laufwerke"));
        // 320 + 120 + 75 = 515 W ≤ 550 W, aber unter der Empfehlung 618 W.
        let n = r.befunde.iter().find(|b| b.regel == "netzteil").unwrap();
        assert_eq!(n.ergebnis, Ergebnis::Passt);
        assert!(n.begruendung.contains("knapp"));
    }

    #[test]
    fn anschluesse_und_betriebssystem() {
        let nb = teil(
            "A-000050",
            Kategorie::Notebook,
            json!({"anschluesse": ["USB-A", "Thunderbolt 4", "HDMI"],
            "betriebssystem": "Windows 11"}),
        );
        let dock = teil(
            "A-000051",
            Kategorie::Dockingstation,
            json!({"anschluss_host": "USB-C",
            "anschluesse": ["DisplayPort", "LAN", "USB-A"]}),
        );
        let mon = teil(
            "A-000052",
            Kategorie::Monitor,
            json!({"anschluesse": ["DisplayPort"]}),
        );
        let sw = teil(
            "A-000053",
            Kategorie::Software,
            json!({"betriebssysteme": ["macOS"]}),
        );
        assert!(passt_sicher(&nb, &dock), "Thunderbolt 4 ist auch USB-C");
        assert!(
            !passt_sicher(&nb, &mon),
            "Monitor nur DisplayPort, Notebook ohne DP"
        );
        let r = pruefen(&[nb.clone(), dock, mon]);
        // Über die Dockingstation passt der Monitor.
        assert!(r.befunde.iter().any(|b| b.regel == "anschluss"
            && b.artikel == ["A-000052", "A-000051"]
            && b.ergebnis == Ergebnis::Passt));
        let r = pruefen(&[nb, sw]);
        assert_eq!(r.ergebnis, Ergebnis::PasstNicht);
    }

    #[test]
    fn ohne_bezug_kein_befund() {
        let nt = teil("A-000060", Kategorie::Netzteil, json!({"leistung_w": 550}));
        let sw = teil(
            "A-000061",
            Kategorie::Software,
            json!({"betriebssysteme": ["Linux"]}),
        );
        let r = pruefen(&[nt.clone(), sw.clone()]);
        assert!(!r.hat_bezug());
        assert_eq!(r.ergebnis, Ergebnis::Passt);
        assert!(!passt_sicher(&nt, &sw), "ohne Regel kein Zubehörvorschlag");
    }

    #[test]
    fn vorlage_weist_falsches_ab() {
        let m: Merkmale = serde_json::from_value(json!({
            "sockel": 5, "speichertypen": ["DDR9"], "farbe": "rot"}))
        .unwrap();
        let f = merkmale_pruefen(Kategorie::Mainboard, &m).unwrap_err();
        assert!(f.iter().any(|x| x.contains("falschen Typ")));
        assert!(f.iter().any(|x| x.contains("DDR9")));
        assert!(f.iter().any(|x| x.contains("farbe")));
        assert!(f.iter().any(|x| x.contains("Pflichtmerkmal formfaktor")));
        for k in Kategorie::ALLE {
            assert_eq!(Kategorie::aus_text(k.als_text()), Some(k));
            assert!(!vorlage(k).is_empty());
        }
    }

    #[test]
    fn thunderbolt_regeln() {
        assert!(anschluss_erfuellt("Thunderbolt 4", "USB-C"));
        assert!(anschluss_erfuellt("Thunderbolt 4", "Thunderbolt 3"));
        assert!(!anschluss_erfuellt("Thunderbolt 3", "Thunderbolt 4"));
        assert!(!anschluss_erfuellt("USB-C", "Thunderbolt 4"));
        assert!(anschluss_erfuellt("Mini-DisplayPort", "DisplayPort"));
    }
}
