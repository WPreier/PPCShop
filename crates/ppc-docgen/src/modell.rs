//! Das Rechnungsdatenmodell `beleg/1` (ShopPlan Kap. 40 „Ein Rechnungsdatenmodell“).
//!
//! Aus diesem einen Modell entstehen alle Ausgaben: das PDF/A-3b (Typst), die
//! E-Rechnungen ebInterface 6.1, Factur-X (CII, EN 16931) und Peppol BIS
//! Billing 3.0 (UBL). Beträge sind ganze Cent (`i64`), Mengen Tausendstel,
//! Steuersätze Hundertstel Prozent (2000 = 20,00 %). Es gibt keine
//! Gleitkommazahlen (Clippy `float_arithmetic = deny`).
//!
//! Das Modell wird als JSON mit dem Beleg gespeichert (`beleg.beleg.modell`)
//! und ist damit selbst Teil des Nachweises. Neue Felder bekommen einen
//! Standardwert, damit ältere Belege lesbar bleiben; eine inkompatible
//! Änderung bekommt `beleg/2`.

use jiff::civil::Date;
use serde::{Deserialize, Serialize};

/// Kennung dieser Modellfassung, steht in jedem Beleg.
pub const MODELL: &str = "beleg/1";

/// Die sechs Belegarten aus ShopPlan Kap. 12 mit ihrem Nummernkreis (Migration 0002).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Art {
    Rechnung,
    Gutschrift,
    Lieferschein,
    Auftragsbestaetigung,
    Mahnung,
    Angebot,
}

impl Art {
    pub const ALLE: [Art; 6] = [
        Art::Rechnung,
        Art::Gutschrift,
        Art::Lieferschein,
        Art::Auftragsbestaetigung,
        Art::Mahnung,
        Art::Angebot,
    ];

    /// Nummernkreis (`beleg.kreis`).
    pub fn kreis(self) -> &'static str {
        match self {
            Art::Rechnung => "RE",
            Art::Gutschrift => "GU",
            Art::Lieferschein => "LS",
            Art::Auftragsbestaetigung => "AU",
            Art::Mahnung => "MA",
            Art::Angebot => "AN",
        }
    }

    /// Überschrift auf dem Beleg.
    pub fn titel(self) -> &'static str {
        match self {
            Art::Rechnung => "Rechnung",
            Art::Gutschrift => "Gutschrift",
            Art::Lieferschein => "Lieferschein",
            Art::Auftragsbestaetigung => "Auftragsbestätigung",
            Art::Mahnung => "Zahlungserinnerung",
            Art::Angebot => "Angebot",
        }
    }

    /// Ereignistyp im Journal (Kap. 06; LIEFERSCHEIN_ERSTELLT und
    /// AUFTRAGSBESTAETIGUNG_ERSTELLT kommen mit Migration 0009).
    pub fn journal_typ(self) -> &'static str {
        match self {
            Art::Rechnung => "RECHNUNG_ERSTELLT",
            Art::Gutschrift => "GUTSCHRIFT_ERSTELLT",
            Art::Lieferschein => "LIEFERSCHEIN_ERSTELLT",
            Art::Auftragsbestaetigung => "AUFTRAGSBESTAETIGUNG_ERSTELLT",
            Art::Mahnung => "MAHNUNG_ERSTELLT",
            Art::Angebot => "ANGEBOT_ERSTELLT",
        }
    }

    /// Rechnungen und Gutschriften sind Rechnungen im Sinne von § 11 UStG und
    /// bekommen die eingebettete E-Rechnung.
    pub fn ist_rechnung(self) -> bool {
        matches!(self, Art::Rechnung | Art::Gutschrift)
    }

    /// Zeigt der Beleg Preise? (Der Lieferschein nicht.)
    pub fn mit_preisen(self) -> bool {
        !matches!(self, Art::Lieferschein)
    }

    /// Hat der Beleg einen EPC-QR-Code zum Bezahlen?
    pub fn mit_zahlcode(self) -> bool {
        matches!(
            self,
            Art::Rechnung | Art::Mahnung | Art::Auftragsbestaetigung
        )
    }

    pub fn aus_kreis(kreis: &str) -> Option<Art> {
        Art::ALLE.into_iter().find(|a| a.kreis() == kreis)
    }
}

/// Anschrift und Kennungen einer Partei.
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
pub struct Partei {
    pub name: String,
    /// Zweite Zeile, z. B. Abteilung oder „z. H. …“.
    #[serde(default)]
    pub zusatz: String,
    pub strasse: String,
    pub plz: String,
    pub ort: String,
    /// ISO 3166-1 Alpha-2, z. B. `AT`.
    pub land: String,
    /// Umsatzsteuer-Identifikationsnummer, z. B. `ATU12345678`.
    #[serde(default)]
    pub uid: Option<String>,
    #[serde(default)]
    pub email: Option<String>,
    /// Kundennummer beim Verkäufer bzw. Firmenbuchnummer beim Verkäufer.
    #[serde(default)]
    pub kennung: Option<String>,
    /// Peppol-Teilnehmerkennung `Schema:Wert`, z. B. `9915:ATU12345678`.
    #[serde(default)]
    pub peppol: Option<String>,
}

/// Der Verkäufer (PPC) mit Bankverbindung und Angaben für den Fuß.
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
pub struct Verkaeufer {
    pub partei: Partei,
    pub iban: String,
    #[serde(default)]
    pub bic: String,
    #[serde(default)]
    pub bank: String,
    #[serde(default)]
    pub telefon: String,
    #[serde(default)]
    pub web: String,
    /// Zeilen im Fuß (Gewerbe, Behörde, Kammer …).
    #[serde(default)]
    pub fuss: Vec<String>,
}

/// Umsatzsteuer-Kategorie nach UNTDID 5305 (EN 16931 BT-151).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
pub enum Kategorie {
    /// Normalsteuersatz und ermäßigte Sätze.
    S,
    /// Nullsatz.
    Z,
    /// Steuerbefreit (mit Grund).
    E,
    /// Übergang der Steuerschuld (Reverse Charge).
    AE,
    /// Innergemeinschaftliche Lieferung.
    K,
    /// Ausfuhrlieferung außerhalb der EU.
    G,
}

impl Kategorie {
    pub fn code(self) -> &'static str {
        match self {
            Kategorie::S => "S",
            Kategorie::Z => "Z",
            Kategorie::E => "E",
            Kategorie::AE => "AE",
            Kategorie::K => "K",
            Kategorie::G => "G",
        }
    }

    /// Hat die Kategorie einen Satz über 0?
    pub fn mit_satz(self) -> bool {
        matches!(self, Kategorie::S)
    }

    /// Vermerk auf dem Beleg und Befreiungsgrund (BT-120) für Kategorien ohne Steuer.
    pub fn vermerk(self) -> Option<&'static str> {
        match self {
            Kategorie::S | Kategorie::Z => None,
            Kategorie::E => Some("Steuerfrei"),
            Kategorie::AE => Some(
                "Übergang der Steuerschuld auf den Leistungsempfänger (Reverse Charge, § 19 UStG bzw. Art. 196 MwStSystRL)",
            ),
            Kategorie::K => Some(
                "Steuerfreie innergemeinschaftliche Lieferung (Art. 6 Abs. 1 und Art. 7 UStG, Art. 138 MwStSystRL)",
            ),
            Kategorie::G => Some("Steuerfreie Ausfuhrlieferung (§ 7 UStG)"),
        }
    }

    /// Befreiungscode VATEX (BT-121) für Kategorien ohne Steuer.
    pub fn vatex(self) -> Option<&'static str> {
        match self {
            Kategorie::AE => Some("VATEX-EU-AE"),
            Kategorie::K => Some("VATEX-EU-IC"),
            Kategorie::G => Some("VATEX-EU-G"),
            _ => None,
        }
    }
}

/// Steuer einer Position.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
pub struct Steuer {
    pub kategorie: Kategorie,
    /// Hundertstel Prozent: 2000 = 20,00 %. Bei allen Kategorien außer S gleich 0.
    pub satz: u32,
}

impl Steuer {
    pub const NORMAL_AT: Steuer = Steuer {
        kategorie: Kategorie::S,
        satz: 2000,
    };
}

/// Eine Position.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Position {
    /// Laufende Positionsnummer ab 1.
    pub nr: u32,
    #[serde(default)]
    pub artikelnummer: String,
    /// Handelsübliche Bezeichnung (§ 11 Abs. 1 Z 3 UStG).
    pub bezeichnung: String,
    /// Menge in Tausendsteln (1 Stück = 1000).
    pub menge: i64,
    /// Einheit nach UN/ECE Rec. 20: `H87` Stück, `HUR` Stunde, `MON` Monat.
    pub einheit: String,
    /// Einzelpreis netto in Cent je Einheit.
    #[serde(default)]
    pub einzelpreis: i64,
    /// Rabatt auf die Position in Cent (netto), z. B. Zahlart-Rabatt.
    #[serde(default)]
    pub rabatt: i64,
    #[serde(default)]
    pub rabatt_grund: String,
    pub steuer: Steuer,
    /// Seriennummern (Lieferschein, Rechnung, Kap. 47 G-02).
    #[serde(default)]
    pub seriennummern: Vec<String>,
    /// Leistungszeitraum der Position (Abos, Kap. 19).
    #[serde(default)]
    pub zeitraum: Option<Zeitraum>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct Zeitraum {
    pub von: Date,
    pub bis: Date,
}

/// Verweis auf einen früheren Beleg (Gutschrift → Rechnung, Lieferschein → Auftrag …).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Bezug {
    pub nummer: String,
    pub datum: Date,
}

/// Zahlungsbedingungen.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Zahlung {
    pub faellig: Date,
    /// Skonto bei Zahlung bis zum Datum (Kap. 08: Rabatt der Zahlart Überweisung).
    #[serde(default)]
    pub skonto: Option<Skonto>,
    /// Text der Zahlart, z. B. „Überweisung“, „SEPA-Lastschrift“.
    pub zahlart: Zahlart,
    /// Mandatsreferenz bei Lastschrift.
    #[serde(default)]
    pub mandat: Option<String>,
    /// IBAN des Kunden bei Lastschrift (wird im PDF gekürzt).
    #[serde(default)]
    pub kunden_iban: Option<String>,
    /// Gläubiger-ID bei Lastschrift.
    #[serde(default)]
    pub glaeubiger_id: Option<String>,
    /// Schon bezahlt (Vorkasse, Karte) in Cent.
    #[serde(default)]
    pub bezahlt: i64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Zahlart {
    Ueberweisung,
    Lastschrift,
    Karte,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct Skonto {
    pub bis: Date,
    /// Hundertstel Prozent: 200 = 2,00 %.
    pub prozent: u32,
}

/// Ein offener Posten auf einer Mahnung.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct OffenerPosten {
    pub nummer: String,
    pub datum: Date,
    pub faellig: Date,
    /// Offener Betrag in Cent.
    pub offen: i64,
}

/// Angaben nur der Mahnung (Kap. 08 Mahnwesen).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Mahnung {
    pub stufe: u8,
    pub posten: Vec<OffenerPosten>,
    /// Mahnspesen in Cent (nicht steuerbar, Schadenersatz).
    #[serde(default)]
    pub spesen: i64,
    /// Verzugszinsen in Cent.
    #[serde(default)]
    pub zinsen: i64,
}

/// Ein Beleg nach `beleg/1`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Beleg {
    /// Immer [`MODELL`].
    pub modell: String,
    pub art: Art,
    /// Belegnummer wie `RE-2027-000001`; wird bei der Ablage aus dem
    /// Nummernkreis vergeben, bis dahin leer.
    #[serde(default)]
    pub nummer: String,
    /// Ausstellungsdatum.
    pub datum: Date,
    /// Tag der Lieferung oder sonstigen Leistung (§ 11 Abs. 1 Z 4 UStG).
    #[serde(default)]
    pub leistungsdatum: Option<Date>,
    /// Leistungszeitraum für den ganzen Beleg.
    #[serde(default)]
    pub leistungszeitraum: Option<Zeitraum>,
    pub verkaeufer: Verkaeufer,
    pub kaeufer: Partei,
    #[serde(default)]
    pub lieferadresse: Option<Partei>,
    /// Bestellzeichen des Kunden (BT-10/BT-13), bei öffentlichen Auftraggebern Pflicht.
    #[serde(default)]
    pub kunden_referenz: Option<String>,
    /// Bezug: Gutschrift → Rechnung, Lieferschein und Rechnung → Auftrag.
    #[serde(default)]
    pub bezug: Vec<Bezug>,
    #[serde(default)]
    pub positionen: Vec<Position>,
    #[serde(default)]
    pub zahlung: Option<Zahlung>,
    #[serde(default)]
    pub mahnung: Option<Mahnung>,
    /// Angebot gültig bis.
    #[serde(default)]
    pub gueltig_bis: Option<Date>,
    /// Freie Hinweise (Gewährleistung, Rücktritt …), je ein Absatz.
    #[serde(default)]
    pub hinweise: Vec<String>,
    /// Währung, derzeit nur `EUR`.
    #[serde(default = "eur")]
    pub waehrung: String,
}

fn eur() -> String {
    "EUR".into()
}

impl Beleg {
    /// Ein leerer Beleg dieser Art mit dem aktuellen Modell.
    pub fn neu(art: Art, datum: Date, verkaeufer: Verkaeufer, kaeufer: Partei) -> Self {
        Beleg {
            modell: MODELL.into(),
            art,
            nummer: String::new(),
            datum,
            leistungsdatum: None,
            leistungszeitraum: None,
            verkaeufer,
            kaeufer,
            lieferadresse: None,
            kunden_referenz: None,
            bezug: Vec::new(),
            positionen: Vec::new(),
            zahlung: None,
            mahnung: None,
            gueltig_bis: None,
            hinweise: Vec::new(),
            waehrung: eur(),
        }
    }
}
