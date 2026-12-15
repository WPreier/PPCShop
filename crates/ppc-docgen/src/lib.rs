//! Belege von PPCShop (Modulwoche 3, ShopPlan Kap. 12, 40; Arbeitspaket AP-2).
//!
//! Ablauf je Beleg:
//!
//! 1. Das Modell [`Beleg`] (`beleg/1`) kommt aus dem Fachmodul (Auftrag,
//!    Rückgabe, Mahnwesen …).
//! 2. [`rechnen`] bildet Positionsbeträge, Steuer je Satz und Summen.
//! 3. [`pflicht::pruefen`] prüft die Pflichtangaben; fehlt etwas, entsteht kein
//!    Beleg ([`Fehler::Pflicht`]).
//! 4. Für Rechnung und Gutschrift entstehen `factur-x.xml` (CII, EN 16931)
//!    und `ebinterface.xml` (ebInterface 6.1) aus denselben Summen.
//! 5. Typst setzt die Vorlage `vorlagen/belege/beleg.typ` zu PDF/A-3b und
//!    bettet beide XML-Dateien ein; dazu EPC-QR-Code und Zahlungsreferenz.
//! 6. [`ablage::ablegen`] vergibt in der Datenbanktransaktion die Belegnummer,
//!    speichert PDF, XML und Modell unveränderlich (Migration 0009) und bucht
//!    den SHA-256 des PDFs ins Journal (`RECHNUNG_ERSTELLT` …).
//!
//! Peppol (UBL) entsteht getrennt mit [`ubl::erzeugen`], wenn ein Empfänger
//! über Peppol beliefert wird (Adapter `ppc-peppol` folgt).

pub mod ablage;
pub mod ansicht;
#[doc(hidden)]
pub mod beispiel;
pub mod cii;
pub mod ebinterface;
pub mod epc;
pub mod modell;
pub mod pdf;
pub mod pflicht;
pub mod rechnen;
pub mod ubl;
pub mod xml;

use sha2::{Digest, Sha256};

pub use modell::{Art, Beleg};
pub use pflicht::Mangel;
pub use rechnen::{Summen, rechnen};

/// Eine erzeugte Datei.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Datei {
    pub name: String,
    pub mime: String,
    pub inhalt: Vec<u8>,
    pub sha256: [u8; 32],
    /// Im PDF eingebettet?
    pub eingebettet: bool,
}

impl Datei {
    fn neu(name: &str, mime: &str, inhalt: Vec<u8>, eingebettet: bool) -> Self {
        Datei {
            name: name.into(),
            mime: mime.into(),
            sha256: Sha256::digest(&inhalt).into(),
            inhalt,
            eingebettet,
        }
    }
}

/// Ergebnis von [`erzeugen`].
#[derive(Debug, Clone)]
pub struct Ausgabe {
    pub pdf: Datei,
    /// Eingebettete E-Rechnungen (leer außer bei Rechnung und Gutschrift).
    pub xml: Vec<Datei>,
    pub summen: Summen,
    /// Kennung der Vorlage (`beleg-1@…`), wird mit dem Beleg gespeichert.
    pub vorlage: String,
    /// Sichtbarer Text des Belegs (Leerraum zusammengefasst).
    pub text: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Fehler {
    /// Pflichtangaben fehlen: kein Beleg.
    Pflicht(Vec<Mangel>),
    /// Beträge außerhalb des Bereichs.
    Rechnen,
    /// Typst konnte die Vorlage nicht setzen.
    Satz(String),
    /// PDF-Nachbearbeitung (Factur-X-Metadaten).
    Pdf(String),
    /// Datenbank oder Journal.
    Ablage(String),
}

impl std::fmt::Display for Fehler {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Pflicht(m) => {
                write!(f, "Pflichtangaben fehlen: ")?;
                for (i, x) in m.iter().enumerate() {
                    if i > 0 {
                        write!(f, "; ")?;
                    }
                    write!(f, "{x}")?;
                }
                Ok(())
            }
            Self::Rechnen => write!(f, "Beträge außerhalb des Bereichs"),
            Self::Satz(e) => write!(f, "Vorlage: {e}"),
            Self::Pdf(e) => write!(f, "PDF: {e}"),
            Self::Ablage(e) => write!(f, "Ablage: {e}"),
        }
    }
}

impl std::error::Error for Fehler {}

/// Zahlungsreferenz (16 Ziffern, MOD 97) zur Belegnummer.
pub fn zahlungsreferenz(nummer: &str) -> Option<String> {
    nummer
        .parse::<ppc_beleg::Belegnummer>()
        .ok()
        .map(|n| n.zahlungsreferenz())
}

/// Ländername für Anschrift und ebInterface.
pub fn land_name(code: &str) -> &str {
    match code {
        "AT" => "Österreich",
        "DE" => "Deutschland",
        "CH" => "Schweiz",
        "LI" => "Liechtenstein",
        "IT" => "Italien",
        "SI" => "Slowenien",
        "HU" => "Ungarn",
        "SK" => "Slowakei",
        "CZ" => "Tschechien",
        "FR" => "Frankreich",
        "NL" => "Niederlande",
        "BE" => "Belgien",
        "LU" => "Luxemburg",
        "PL" => "Polen",
        "HR" => "Kroatien",
        andere => andere,
    }
}

/// Lieferanschrift für die E-Rechnung: die abweichende Lieferadresse, bei
/// ig Lieferung sonst die Anschrift des Käufers (EN 16931 BR-IC-12 verlangt
/// das Lieferland).
pub fn lieferziel(b: &Beleg) -> Option<modell::Partei> {
    b.lieferadresse.clone().or_else(|| {
        b.positionen
            .iter()
            .any(|p| p.steuer.kategorie == modell::Kategorie::K)
            .then(|| b.kaeufer.clone())
    })
}

/// Zahlungsbedingungen als Satz (PDF, CII BT-20, UBL PaymentTerms).
pub fn zahlungstext(b: &Beleg, s: &Summen) -> String {
    let Some(z) = &b.zahlung else {
        return String::new();
    };
    let d = ansicht::datum;
    if b.art == Art::Gutschrift {
        return format!(
            "Der Betrag von {} € wird bis {} erstattet.",
            rechnen::euro(s.zahlbar),
            d(z.faellig)
        );
    }
    if s.zahlbar <= 0 {
        return "Der Betrag ist bereits bezahlt.".into();
    }
    let mut t = format!("Zahlbar bis {} ohne Abzug.", d(z.faellig));
    if let Some(sk) = &s.skonto {
        t = format!(
            "Zahlbar bis {} mit {} % Skonto ({} €, zu zahlen {} €), bis {} ohne Abzug.",
            d(sk.bis),
            rechnen::prozent_text(sk.prozent),
            rechnen::euro(sk.betrag),
            rechnen::euro(sk.zahlbar),
            d(z.faellig)
        );
    }
    t
}

/// Rechnet, prüft und erzeugt PDF/A-3b mit eingebetteter E-Rechnung.
///
/// `b.nummer` muss gesetzt sein (siehe [`ablage::ablegen`], die die Nummer
/// vergibt und dann diese Funktion aufruft).
pub fn erzeugen(b: &Beleg) -> Result<Ausgabe, Fehler> {
    let summen = rechnen(b).map_err(|_| Fehler::Rechnen)?;
    let maengel = pflicht::pruefen(b, &summen);
    if !maengel.is_empty() {
        return Err(Fehler::Pflicht(maengel));
    }
    let mut xml = Vec::new();
    if b.art.ist_rechnung() {
        xml.push(Datei::neu(
            "factur-x.xml",
            "text/xml",
            cii::erzeugen(b, &summen).into_bytes(),
            true,
        ));
        xml.push(Datei::neu(
            "ebinterface.xml",
            "text/xml",
            ebinterface::erzeugen(b, &summen).into_bytes(),
            true,
        ));
    }
    let referenz = zahlungsreferenz(&b.nummer).unwrap_or_default();
    let code = (b.art.mit_zahlcode()
        && b.zahlung
            .as_ref()
            .is_some_and(|z| z.zahlart == modell::Zahlart::Ueberweisung))
    .then(|| {
        epc::inhalt(
            &b.verkaeufer.partei.name,
            &b.verkaeufer.iban,
            &b.verkaeufer.bic,
            summen.zahlbar,
            &referenz,
        )
    })
    .flatten()
    .and_then(|t| epc::svg(&t));

    let vorlage = pdf::vorlage_kennung();
    let a = ansicht::bauen(
        b,
        &summen,
        code.is_some(),
        xml.iter().map(|d| d.name.clone()).collect(),
        &vorlage,
    );
    let daten = serde_json::to_vec(&a).map_err(|e| Fehler::Satz(e.to_string()))?;
    let mut dateien: Vec<(&str, Vec<u8>)> = vec![("/daten.json", daten)];
    if let Some(c) = code {
        dateien.push(("/zahlcode.svg", c.into_bytes()));
    }
    for d in &xml {
        let pfad = if d.name == "factur-x.xml" {
            "/factur-x.xml"
        } else {
            "/ebinterface.xml"
        };
        dateien.push((pfad, d.inhalt.clone()));
    }
    let (mut roh, text) = pdf::setzen(&dateien, &b.nummer, b.datum).map_err(Fehler::Satz)?;
    // Kap. 40: PDF-Text und XML zeigen dieselben Werte. Die XML-Dateien
    // entstehen aus `summen`; hier wird geprüft, dass der gesetzte Text sie zeigt.
    let text = text.split_whitespace().collect::<Vec<_>>().join(" ");
    let gruppiert = b
        .nummer
        .parse::<ppc_beleg::Belegnummer>()
        .map(|n| n.zahlungsreferenz_gruppiert())
        .unwrap_or_default();
    let mut pflicht = vec![b.nummer.clone(), gruppiert];
    if b.art.mit_preisen() {
        pflicht.push(format!("{} €", rechnen::euro(summen.zahlbar)));
    }
    if b.art.ist_rechnung() {
        pflicht.push(rechnen::euro(summen.netto));
        pflicht.push(rechnen::euro(summen.brutto));
        pflicht.extend(summen.steuern.iter().map(|t| rechnen::euro(t.betrag)));
        pflicht.extend(b.verkaeufer.partei.uid.clone());
        pflicht.extend(b.kaeufer.uid.clone());
    }
    if let Some(fehlt) = pflicht.iter().find(|w| !text.contains(w.as_str())) {
        return Err(Fehler::Satz(format!(
            "Wert {fehlt} fehlt im gesetzten Beleg"
        )));
    }
    let sichtbar = text;
    if b.art.ist_rechnung() {
        roh = pdf::facturx_xmp(&roh).map_err(Fehler::Pdf)?;
    }
    Ok(Ausgabe {
        pdf: Datei::neu(&format!("{}.pdf", b.nummer), "application/pdf", roh, false),
        xml,
        summen,
        vorlage,
        text: sichtbar,
    })
}
