// Co-author: OpenAI Codex
//! Compulsory information before creating (ShopPlan, chap. 12: "If a feature is missing, no proof
//! is given").
//!
//! For invoices and credits, the characteristics according to § 11 para. 1 Z 3 UStG (invoices over
//! 400 € gross, PPC always issues the full form):
//!
//! | Merkmal | Prüfung |
//! |---|---|
//! | Name und Anschrift des Lieferanten | `verkaeufer.partei` vollständig |
//! | Name und Anschrift des Empfängers | `kaeufer` vollständig |
//! | Menge und handelsübliche Bezeichnung | jede Position mit Bezeichnung und Menge > 0 |
//! | Tag bzw. Zeitraum der Lieferung oder Leistung | `leistungsdatum`, `leistungszeitraum` oder Zeitraum je Position |
//! | Entgelt und Steuersatz, Steuerbetrag | gerechnet (`rechnen`), Satz passt zur Kategorie |
//! | Ausstellungsdatum | `datum`, im Jahr der Nummer |
//! | fortlaufende Nummer | gültige Belegnummer des passenden Kreises |
//! | UID des Lieferanten | Pflicht |
//! | UID des Empfängers | über 10.000 € brutto; immer bei ig Lieferung und Reverse Charge |
//! | Vermerke | ig Lieferung, Reverse Charge, Ausfuhr (aus der Kategorie) |
//!
//! The rules of the other types of documents (reference to credit, item of reminder, validity of
//! the offer).

use ppc_beleg::Belegnummer;

use crate::modell::{Art, Beleg, Kategorie, Partei};
use crate::rechnen::Summen;

/// Ab diesem Bruttobetrag (Cent) braucht die Rechnung die UID des Empfängers
/// (§ 11 Abs. 1 Z 3 lit. i UStG).
pub const UID_EMPFAENGER_AB: i64 = 1_000_000;

/// EU Member States (ISO 3166-1, Greece as a `GR`; UID prefix `EL`).
pub const EU: [&str; 27] = [
    "AT", "BE", "BG", "CY", "CZ", "DE", "DK", "EE", "ES", "FI", "FR", "GR", "HR", "HU", "IE", "IT",
    "LT", "LU", "LV", "MT", "NL", "PL", "PT", "RO", "SE", "SI", "SK",
];

/// A missing or false feature.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Mangel {
    pub feld: String,
    pub text: &'static str,
}

impl std::fmt::Display for Mangel {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{}: {}", self.feld, self.text)
    }
}

fn anschrift(m: &mut Vec<Mangel>, wer: &str, p: &Partei) {
    for (feld, wert) in [
        ("name", &p.name),
        ("strasse", &p.strasse),
        ("plz", &p.plz),
        ("ort", &p.ort),
    ] {
        if wert.trim().is_empty() {
            m.push(Mangel {
                feld: format!("{wer}.{feld}"),
                text: "fehlt",
            });
        }
    }
    if p.land.len() != 2 || !p.land.bytes().all(|b| b.is_ascii_uppercase()) {
        m.push(Mangel {
            feld: format!("{wer}.land"),
            text: "ISO-3166-Code mit zwei Großbuchstaben",
        });
    }
}

fn uid_gueltig(uid: &str) -> bool {
    uid.len() >= 4
        && uid.len() <= 14
        && uid.bytes().take(2).all(|b| b.is_ascii_uppercase())
        && uid.bytes().skip(2).all(|b| b.is_ascii_alphanumeric())
}

/// Check a receipt with its sums. Empty means: can be created.
pub fn pruefen(b: &Beleg, s: &Summen) -> Vec<Mangel> {
    let mut m = Vec::new();
    let mut fehlt = |feld: &str, text: &'static str| {
        m.push(Mangel {
            feld: feld.into(),
            text,
        })
    };
    if b.modell != crate::modell::MODELL {
        fehlt("modell", "unbekannte Modellfassung");
    }
    if b.waehrung != "EUR" {
        fehlt("waehrung", "derzeit nur EUR");
    }
    match b.nummer.parse::<Belegnummer>() {
        Ok(n) => {
            if n.kreis() != b.art.kreis() {
                fehlt("nummer", "Kreis passt nicht zur Belegart");
            }
            if i32::from(n.jahr()) != i32::from(b.datum.year()) {
                fehlt(
                    "nummer",
                    "Jahr der Nummer ist nicht das Jahr des Ausstellungsdatums",
                );
            }
        }
        Err(_) => fehlt("nummer", "keine gültige Belegnummer"),
    }
    let mut m2 = Vec::new();
    anschrift(&mut m2, "verkaeufer", &b.verkaeufer.partei);
    anschrift(&mut m2, "kaeufer", &b.kaeufer);
    if let Some(l) = &b.lieferadresse {
        anschrift(&mut m2, "lieferadresse", l);
    }
    m.append(&mut m2);
    let mut fehlt = |feld: &str, text: &'static str| {
        m.push(Mangel {
            feld: feld.into(),
            text,
        })
    };

    for (i, p) in b.positionen.iter().enumerate() {
        let f = |x: &str| format!("positionen[{i}].{x}");
        if p.nr as usize != i + 1 {
            fehlt(&f("nr"), "Positionen laufend ab 1 nummerieren");
        }
        if p.bezeichnung.trim().is_empty() {
            fehlt(&f("bezeichnung"), "handelsübliche Bezeichnung fehlt");
        }
        if p.menge <= 0 {
            fehlt(&f("menge"), "Menge muss größer 0 sein");
        }
        if p.einheit.is_empty() || p.einheit.len() > 3 {
            fehlt(&f("einheit"), "Einheit nach UN/ECE Rec. 20");
        }
        if b.art.mit_preisen() && (p.einzelpreis < 0 || p.rabatt < 0) {
            fehlt(
                &f("einzelpreis"),
                "Preis und Rabatt nicht negativ (Gutschrift statt Minus)",
            );
        }
        let satz_ok = if p.steuer.kategorie.mit_satz() {
            p.steuer.satz > 0 && p.steuer.satz < 10_000
        } else {
            p.steuer.satz == 0
        };
        if !satz_ok {
            fehlt(&f("steuer"), "Steuersatz passt nicht zur Kategorie");
        }
        if p.steuer.kategorie == Kategorie::E {
            fehlt(
                &f("steuer"),
                "Kategorie E braucht einen Befreiungsgrund; derzeit nicht vorgesehen",
            );
        }
        if let Some(z) = p.zeitraum
            && z.bis < z.von
        {
            fehlt(&f("zeitraum"), "Ende vor Beginn");
        }
    }

    match b.art {
        Art::Mahnung => {
            match &b.mahnung {
                None => fehlt("mahnung", "Angaben der Mahnung fehlen"),
                Some(x) if x.posten.is_empty() => fehlt("mahnung.posten", "kein offener Posten"),
                Some(x) => {
                    if x.posten.iter().any(|p| p.offen <= 0) {
                        fehlt("mahnung.posten", "offener Betrag muss größer 0 sein");
                    }
                    if x.spesen < 0 || x.zinsen < 0 {
                        fehlt("mahnung", "Spesen und Zinsen nicht negativ");
                    }
                }
            }
            if !b.positionen.is_empty() {
                fehlt(
                    "positionen",
                    "Mahnung hat keine Positionen, nur offene Posten",
                );
            }
        }
        _ => {
            if b.positionen.is_empty() {
                fehlt("positionen", "mindestens eine Position");
            }
            if b.mahnung.is_some() {
                fehlt("mahnung", "nur bei der Mahnung");
            }
        }
    }
    if b.art == Art::Angebot && b.gueltig_bis.is_none_or(|g| g < b.datum) {
        fehlt(
            "gueltig_bis",
            "Angebot braucht ein Gültigkeitsdatum ab dem Ausstellungstag",
        );
    }
    if b.art == Art::Gutschrift && b.bezug.is_empty() {
        fehlt("bezug", "Gutschrift braucht die Originalrechnung (Kap. 12)");
    }
    if let Some(z) = &b.zahlung {
        if b.art == Art::Auftragsbestaetigung {
            fehlt(
                "zahlung",
                "Auftragsbestätigungen enthalten keine Zahlungsdaten",
            );
        }
        if z.faellig < b.datum {
            fehlt("zahlung.faellig", "Fälligkeit vor dem Ausstellungsdatum");
        }
        if z.bezahlt < 0 {
            fehlt("zahlung.bezahlt", "nicht negativ");
        }
        if let Some(sk) = z.skonto
            && (sk.bis < b.datum || sk.bis > z.faellig || sk.prozent == 0 || sk.prozent >= 10_000)
        {
            fehlt(
                "zahlung.skonto",
                "Skonto: Datum zwischen Ausstellung und Fälligkeit, Satz über 0 und unter 100 %",
            );
        }
        if z.zahlart == crate::modell::Zahlart::Lastschrift
            && (z.mandat.is_none() || z.glaeubiger_id.is_none() || z.kunden_iban.is_none())
        {
            fehlt(
                "zahlung",
                "Lastschrift braucht Mandat, Gläubiger-ID und IBAN des Kunden",
            );
        }
    }
    if b.art.mit_zahlcode() && b.verkaeufer.iban.trim().is_empty() {
        fehlt("verkaeufer.iban", "IBAN für Überweisung und Zahlcode fehlt");
    }
    if !b.art.ist_rechnung() {
        return m;
    }

    // § 11 UStG
    if b.zahlung.is_none() {
        fehlt("zahlung", "Zahlungsbedingungen fehlen");
    }
    let leistung = b.leistungsdatum.is_some()
        || b.leistungszeitraum.is_some()
        || (!b.positionen.is_empty() && b.positionen.iter().all(|p| p.zeitraum.is_some()));
    if !leistung {
        fehlt(
            "leistungsdatum",
            "Tag oder Zeitraum der Lieferung bzw. Leistung fehlt",
        );
    }
    match &b.verkaeufer.partei.uid {
        Some(u) if uid_gueltig(u) => {}
        _ => fehlt(
            "verkaeufer.uid",
            "UID des Lieferanten fehlt oder ist ungültig",
        ),
    }
    let kaeufer_uid = b.kaeufer.uid.as_deref().filter(|u| uid_gueltig(u));
    if b.kaeufer.uid.is_some() && kaeufer_uid.is_none() {
        fehlt("kaeufer.uid", "UID des Empfängers ungültig");
    }
    let kategorien: Vec<Kategorie> = s.steuern.iter().map(|x| x.steuer.kategorie).collect();
    let braucht_uid = s.brutto > UID_EMPFAENGER_AB
        || kategorien
            .iter()
            .any(|k| matches!(k, Kategorie::AE | Kategorie::K));
    if braucht_uid && kaeufer_uid.is_none() {
        fehlt(
            "kaeufer.uid",
            "UID des Empfängers nötig (über 10.000 € brutto, ig Lieferung oder Reverse Charge)",
        );
    }
    if kategorien.contains(&Kategorie::K) {
        let l = b.kaeufer.land.as_str();
        let ziel = b.lieferadresse.as_ref().map_or(l, |x| x.land.as_str());
        if ziel == b.verkaeufer.partei.land || !EU.contains(&ziel) {
            fehlt(
                "kaeufer.land",
                "ig Lieferung nur in einen anderen EU-Mitgliedstaat",
            );
        }
    }
    if kategorien.contains(&Kategorie::G) {
        let ziel = b
            .lieferadresse
            .as_ref()
            .map_or(b.kaeufer.land.as_str(), |x| x.land.as_str());
        if EU.contains(&ziel) {
            fehlt("kaeufer.land", "Ausfuhrlieferung nur außerhalb der EU");
        }
    }
    if s.brutto <= 0 {
        fehlt("positionen", "Rechnungsbetrag muss größer 0 sein");
    }
    m
}
