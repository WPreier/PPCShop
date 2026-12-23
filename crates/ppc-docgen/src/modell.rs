// Co-author: OpenAI Codex
//! The accounting data model `beleg/1` (ShopPlan Chapter 40 "A model of invoice data").
//!
//! From this one model all issues are generated: the PDF/A-3b (typest), the e-invoices ebInterface
//! 6.1, Factur-X (CII, EN 16931) and Peppol BIS Billing 3.0 (UBL). Amounts are whole cents (`i64`),
//! quantities thousandths, tax rates hundredths of a percent (2000 = 20.00 %). There are no
//! floating point numbers (clippy) `float_arithmetic = deny`).
//!
//! The model is stored as JSON with the document (`beleg.beleg.modell`) and is thus itself part of
//! the evidence. New fields get a default value to keep older documents readable; an incompatible
//! change is made `beleg/2`.

use jiff::civil::Date;
use serde::{Deserialize, Serialize};

/// The identification of this model version is in every document.
pub const MODELL: &str = "beleg/1";

/// The six types of documents from ShopPlan chapter 12 with their number circle (migration 0002).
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

    /// Numbering circle (`beleg.kreis`).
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

    /// Title on the receipt.
    pub fn titel(self, s: Sprache) -> &'static str {
        match self {
            Art::Rechnung => s.w("Rechnung", "Invoice"),
            Art::Gutschrift => s.w("Gutschrift", "Credit note"),
            Art::Lieferschein => s.w("Lieferschein", "Delivery note"),
            Art::Auftragsbestaetigung => s.w("Auftragsbestätigung", "Order confirmation"),
            Art::Mahnung => s.w("Zahlungserinnerung", "Payment reminder"),
            Art::Angebot => s.w("Angebot", "Quotation"),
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

    /// Invoices and credits are invoices within the meaning of § 11 UStG and receive the embedded
    /// e-bill.
    pub fn ist_rechnung(self) -> bool {
        matches!(self, Art::Rechnung | Art::Gutschrift)
    }

    /// Does the receipt show prices? (The delivery note is not.)
    pub fn mit_preisen(self) -> bool {
        !matches!(self, Art::Lieferschein)
    }

    /// Does the receipt have an EPC QR code for paying?
    pub fn mit_zahlcode(self) -> bool {
        matches!(self, Art::Rechnung | Art::Mahnung)
    }

    pub fn aus_kreis(kreis: &str) -> Option<Art> {
        Art::ALLE.into_iter().find(|a| a.kreis() == kreis)
    }
}

/// Language of the visible texts of a document. Numbers, codes and amounts are the same in both.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Sprache {
    #[default]
    De,
    En,
}

impl Sprache {
    pub fn ist_deutsch(&self) -> bool {
        *self == Sprache::De
    }

    pub fn code(self) -> &'static str {
        self.w("de", "en")
    }

    /// Selects the text for this language.
    pub fn w(self, deutsch: &'static str, englisch: &'static str) -> &'static str {
        match self {
            Sprache::De => deutsch,
            Sprache::En => englisch,
        }
    }

    /// Turns a number in German spelling (`1.234,56`) into the spelling of this language.
    pub fn zahl(self, text: String) -> String {
        match self {
            Sprache::De => text,
            Sprache::En => text
                .chars()
                .map(|c| match c {
                    '.' => ',',
                    ',' => '.',
                    c => c,
                })
                .collect(),
        }
    }
}

/// Address and identification of a party.
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
pub struct Partei {
    pub name: String,
    /// Additional address line, e.g. "z. H. …".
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
    /// Identifier; for the seller the company register number.
    #[serde(default)]
    pub kennung: Option<String>,
    /// Peppol Participant Identification `Schema:Wert`, z. B. `9915:ATU12345678`.
    #[serde(default)]
    pub peppol: Option<String>,
}

/// The seller (PPC) with bank details and information for the foot.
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
    /// Lines in the foot (trade, authority, chamber ...).
    #[serde(default)]
    pub fuss: Vec<String>,
}

/// Value added tax category according to UNTDID 5305 (EN 16931 BT-151).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
pub enum Kategorie {
    /// Normal rate and reduced rates.
    S,
    /// Zero.
    Z,
    /// Exempted (with reason).
    E,
    /// Transfer of the tax liability (reverse charge).
    AE,
    /// Internal delivery.
    K,
    /// Exports outside the EU.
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

    /// Does the category have a set of 0?
    pub fn mit_satz(self) -> bool {
        matches!(self, Kategorie::S)
    }

    /// Note on the supporting document and the ground for exemption (BT-120) for categories without
    /// tax.
    pub fn vermerk(self, s: Sprache) -> Option<&'static str> {
        match self {
            Kategorie::S | Kategorie::Z => None,
            Kategorie::E => Some(s.w("Steuerfrei", "VAT exempt")),
            Kategorie::AE => Some(s.w(
                "Übergang der Steuerschuld auf den Leistungsempfänger (Reverse Charge, § 19 UStG bzw. Art. 196 MwStSystRL)",
                "Reverse charge: the recipient is liable for the VAT (§ 19 UStG, Art. 196 VAT Directive 2006/112/EC)",
            )),
            Kategorie::K => Some(s.w(
                "Steuerfreie innergemeinschaftliche Lieferung (Art. 6 Abs. 1 und Art. 7 UStG, Art. 138 MwStSystRL)",
                "VAT-exempt intra-Community supply (Art. 6(1) and Art. 7 UStG, Art. 138 VAT Directive 2006/112/EC)",
            )),
            Kategorie::G => Some(s.w(
                "Steuerfreie Ausfuhrlieferung (§ 7 UStG)",
                "VAT-exempt export supply (§ 7 UStG)",
            )),
        }
    }

    /// VATEX (BT-121) exemption code for categories without tax.
    pub fn vatex(self) -> Option<&'static str> {
        match self {
            Kategorie::AE => Some("VATEX-EU-AE"),
            Kategorie::K => Some("VATEX-EU-IC"),
            Kategorie::G => Some("VATEX-EU-G"),
            _ => None,
        }
    }
}

/// Control a position.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
pub struct Steuer {
    pub kategorie: Kategorie,
    /// One hundredth of a percent: 2000 = 20,00%. For all categories except S equals 0.
    pub satz: u32,
}

impl Steuer {
    pub const NORMAL_AT: Steuer = Steuer {
        kategorie: Kategorie::S,
        satz: 2000,
    };
}

/// One position.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Position {
    /// Current heading number from 1.
    pub nr: u32,
    #[serde(default)]
    pub artikelnummer: String,
    /// Commercial name (§ 11 para. 1 Z 3 UStG).
    pub bezeichnung: String,
    /// Quantity in thousands (1 piece = 1000).
    pub menge: i64,
    /// Einheit nach UN/ECE Rec. 20: `H87` Stück, `HUR` Stunde, `MON` Monat.
    pub einheit: String,
    /// Unit price net in cents per unit.
    #[serde(default)]
    pub einzelpreis: i64,
    /// The discount on the position in cents (net), e.g. B. Pay-type discount.
    #[serde(default)]
    pub rabatt: i64,
    #[serde(default)]
    pub rabatt_grund: String,
    pub steuer: Steuer,
    /// Serial numbers (delivery note, invoice, chap. 47 G-02).
    #[serde(default)]
    pub seriennummern: Vec<String>,
    /// The period of performance of the position (Abos, chap. 19).
    #[serde(default)]
    pub zeitraum: Option<Zeitraum>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct Zeitraum {
    pub von: Date,
    pub bis: Date,
}

/// Reference to an earlier document (credit → invoice, delivery note → order ...).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Bezug {
    pub nummer: String,
    pub datum: Date,
}

/// Payment terms.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Zahlung {
    pub faellig: Date,
    /// Discount on payment by date (Ch. 08: discount on payment method bank transfer).
    #[serde(default)]
    pub skonto: Option<Skonto>,
    /// Text der Zahlart, z. B. „Überweisung“, „SEPA-Lastschrift“.
    pub zahlart: Zahlart,
    /// Mandate reference for direct debit.
    #[serde(default)]
    pub mandat: Option<String>,
    /// IBAN of the customer with direct debit (will be shortened in PDF).
    #[serde(default)]
    pub kunden_iban: Option<String>,
    /// Creditor ID at direct debit.
    #[serde(default)]
    pub glaeubiger_id: Option<String>,
    /// Already paid (prepayment, card) in cents.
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

/// An open post on a reminder.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct OffenerPosten {
    pub nummer: String,
    pub datum: Date,
    pub faellig: Date,
    /// Open amount in cents.
    pub offen: i64,
}

/// Information only on the warning (Ch. 08 Mahnwesen).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Mahnung {
    pub stufe: u8,
    pub posten: Vec<OffenerPosten>,
    /// Mahnspesen in cents (not taxable, damages).
    #[serde(default)]
    pub spesen: i64,
    /// Late interest in cents.
    #[serde(default)]
    pub zinsen: i64,
}

/// A proof of `beleg/1`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Beleg {
    /// Always [`MODELL`].
    pub modell: String,
    pub art: Art,
    /// Reference number as `RE-2027-000001`; is given at the filing from the number circle, until
    /// then empty.
    #[serde(default)]
    pub nummer: String,
    /// Date of issue.
    pub datum: Date,
    /// Date of delivery or other service (§ 11 para. 1 Z 4 UStG).
    #[serde(default)]
    pub leistungsdatum: Option<Date>,
    /// Performance period for the whole document.
    #[serde(default)]
    pub leistungszeitraum: Option<Zeitraum>,
    pub verkaeufer: Verkaeufer,
    pub kaeufer: Partei,
    #[serde(default)]
    pub lieferadresse: Option<Partei>,
    /// Customer's order mark (BT-10/BT-13), mandatory for contracting authorities.
    #[serde(default)]
    pub kunden_referenz: Option<String>,
    /// Reference: Credit → Invoice, delivery note and invoice → Order.
    #[serde(default)]
    pub bezug: Vec<Bezug>,
    #[serde(default)]
    pub positionen: Vec<Position>,
    #[serde(default)]
    pub zahlung: Option<Zahlung>,
    #[serde(default)]
    pub mahnung: Option<Mahnung>,
    /// Offer valid until.
    #[serde(default)]
    pub gueltig_bis: Option<Date>,
    /// Free advice (guarantee, resignation ...), one paragraph each.
    #[serde(default)]
    pub hinweise: Vec<String>,
    /// Currency, currently only `EUR`.
    #[serde(default = "eur")]
    pub waehrung: String,
    /// Language of the texts. German is not written, so that the stored model and its hash stay the
    /// same as before this field existed.
    #[serde(default, skip_serializing_if = "Sprache::ist_deutsch")]
    pub sprache: Sprache,
}

fn eur() -> String {
    "EUR".into()
}

impl Beleg {
    /// An empty example of this type with the current model.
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
            sprache: Sprache::De,
        }
    }
}

impl Beleg {
    /// Domestic Austrian documents omit the BIC, including electronic payment data.
    pub fn payment_bic(&self) -> &str {
        if self.verkaeufer.partei.land == "AT" && self.kaeufer.land == "AT" {
            ""
        } else {
            &self.verkaeufer.bic
        }
    }
}
