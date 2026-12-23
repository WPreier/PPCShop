// Co-author: OpenAI Codex
//! Documents from PPCShop (Module Week 3, ShopPlan, chap. 12, 40; Work Package AP-2).
//!
//! Expiry per document:
//!
//! 1. The model [`Beleg`] (`beleg/1`) comes from the module (contract,
//!    Return, rebuke ...).
//! 2. [`rechnen`] forms the items, taxes per rate and sums.
//! 3. [`pflicht::pruefen`] checks the mandatory information; if something is missing, no
//!    Subsidy ([`Fehler::Pflicht`]).
//! 4. For account and crediting arise `factur-x.xml` (CII, EN 16931)
//!    and `ebinterface.xml` (ebInterface 6.1) from the same sums.
//! 5. Typest sets the template `vorlagen/belege/beleg.typ` on PDF/A-3b and
//!    embeds both XML files, including EPC QR code and payment reference.
//! 6. [`ablage::ablegen`] assigns the supporting number in the database transaction;
//!    speichert PDF, XML und Modell unveränderlich (Migration 0009) und bucht
//!    den SHA-256 des PDFs ins Journal (`RECHNUNG_ERSTELLT` …).
//!
//! Peppol (UBL) is produced separately with [`ubl::erzeugen`] if a receiver is supplied via Peppol
//! (adapter `ppc-peppol` The

pub mod ablage;
pub mod ansicht;
#[doc(hidden)]
pub mod beispiel;
pub mod cii;
pub mod ebinterface;
pub mod epc;
pub mod lab;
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

/// A created file.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Datei {
    pub name: String,
    pub mime: String,
    pub inhalt: Vec<u8>,
    pub sha256: [u8; 32],
    /// Embedded in PDF?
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

/// Result of [`erzeugen`].
#[derive(Debug, Clone)]
pub struct Ausgabe {
    pub pdf: Datei,
    /// Embedded e-invoices (empty except for invoice and credit).
    pub xml: Vec<Datei>,
    pub summen: Summen,
    /// Template identifier (`beleg-1@…`), is stored with the receipt.
    pub vorlage: String,
    /// Visible text of the document (empty space summarized).
    pub text: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Fehler {
    /// Mandatory information missing: no supporting document.
    Pflicht(Vec<Mangel>),
    /// Amounts outside the scope.
    Rechnen,
    /// Typest could not set the template.
    Satz(String),
    /// PDF post-processing (factur X metadata).
    Pdf(String),
    /// Database or journal.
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

/// Payment reference (16 digits, MOD 97) to the supporting number.
pub fn zahlungsreferenz(nummer: &str) -> Option<String> {
    nummer
        .parse::<ppc_beleg::Belegnummer>()
        .ok()
        .map(|n| n.zahlungsreferenz())
}

/// Country name for address and ebInterface.
pub fn land_name(code: &str, s: modell::Sprache) -> &str {
    match code {
        "AT" => s.w("Österreich", "Austria"),
        "DE" => s.w("Deutschland", "Germany"),
        "CH" => s.w("Schweiz", "Switzerland"),
        "LI" => "Liechtenstein",
        "IT" => s.w("Italien", "Italy"),
        "SI" => s.w("Slowenien", "Slovenia"),
        "HU" => s.w("Ungarn", "Hungary"),
        "SK" => s.w("Slowakei", "Slovakia"),
        "CZ" => s.w("Tschechien", "Czechia"),
        "FR" => s.w("Frankreich", "France"),
        "NL" => s.w("Niederlande", "Netherlands"),
        "BE" => s.w("Belgien", "Belgium"),
        "LU" => s.w("Luxemburg", "Luxembourg"),
        "PL" => s.w("Polen", "Poland"),
        "HR" => s.w("Kroatien", "Croatia"),
        andere => andere,
    }
}

/// Delivery address for e-invoice: the different delivery address, otherwise the address of the
/// buyer for delivery (EN 16931 BR-IC-12 requires the delivery country).
pub fn lieferziel(b: &Beleg) -> Option<modell::Partei> {
    b.lieferadresse.clone().or_else(|| {
        b.positionen
            .iter()
            .any(|p| p.steuer.kategorie == modell::Kategorie::K)
            .then(|| b.kaeufer.clone())
    })
}

/// Payment terms as set (PDF, CII BT-20, UBL PaymentTerms).
pub fn zahlungstext(b: &Beleg, s: &Summen) -> String {
    let Some(z) = &b.zahlung else {
        return String::new();
    };
    let sp = b.sprache;
    let d = |t| ansicht::datum(t, sp);
    let euro = |c| sp.zahl(rechnen::euro(c));
    if b.art == Art::Gutschrift {
        let (betrag, bis) = (euro(s.zahlbar), d(z.faellig));
        return match sp {
            modell::Sprache::De => format!("Der Betrag von {betrag} € wird bis {bis} erstattet."),
            modell::Sprache::En => format!("The amount of {betrag} € will be refunded by {bis}."),
        };
    }
    if s.zahlbar <= 0 {
        return sp
            .w(
                "Der Betrag ist bereits bezahlt.",
                "The amount has already been paid.",
            )
            .into();
    }
    if sp == modell::Sprache::En {
        return match &s.skonto {
            None => format!("Payable by {} without deduction.", d(z.faellig)),
            Some(sk) => format!(
                "If you pay by {}, you receive an early payment discount of {} % ({} €). In that case please transfer {} €. Without the discount, the full amount is due by {}.",
                d(sk.bis),
                sp.zahl(rechnen::prozent_text(sk.prozent)),
                euro(sk.betrag),
                euro(sk.zahlbar),
                d(z.faellig)
            ),
        };
    }
    let mut t = format!("Zahlbar bis {} ohne Abzug.", d(z.faellig));
    if let Some(sk) = &s.skonto {
        t = format!(
            "Bei Zahlung bis {} erhalten Sie {} % Skonto ({} €). Bitte überweisen Sie dann {} €. Ohne Skonto ist der volle Betrag bis {} fällig.",
            d(sk.bis),
            rechnen::prozent_text(sk.prozent),
            euro(sk.betrag),
            euro(sk.zahlbar),
            d(z.faellig)
        );
    }
    t
}

/// Calculates, checks and generates PDF/A-3b with embedded e-invoice.
///
/// `b.nummer` must be set (see [`ablage::ablegen`] that gives the number and then calls this
/// function).
pub fn erzeugen(b: &Beleg) -> Result<Ausgabe, Fehler> {
    render_document(b, true, None)
}

/// Lab samples must never contain a scannable payment instruction.
pub fn render_sample(b: &Beleg) -> Result<Ausgabe, Fehler> {
    render_document(b, false, None)
}
fn render_document(
    b: &Beleg,
    payment_code: bool,
    layout: Option<&lab::Layout>,
) -> Result<Ausgabe, Fehler> {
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
    let code = (payment_code
        && b.art.mit_zahlcode()
        && b.zahlung
            .as_ref()
            .is_some_and(|z| z.zahlart == modell::Zahlart::Ueberweisung))
    .then(|| {
        epc::inhalt(
            &b.verkaeufer.partei.name,
            &b.verkaeufer.iban,
            b.payment_bic(),
            summen.zahlbar,
            &referenz,
        )
    })
    .flatten()
    .and_then(|t| epc::svg(&t));

    let vorlage = pdf::vorlage_kennung();
    let mut a = ansicht::bauen(
        b,
        &summen,
        code.is_some(),
        xml.iter().map(|d| d.name.clone()).collect(),
        &vorlage,
    );
    if let Some(style) = layout {
        if !style.intro.trim().is_empty() {
            a.einleitung.clone_from(&style.intro);
        }
        if !style.note.trim().is_empty() {
            a.hinweise.push(style.note.clone());
        }
    }
    let mut view = serde_json::to_value(&a).map_err(|e| Fehler::Satz(e.to_string()))?;
    view["layout"] = serde_json::json!(layout);
    let daten = serde_json::to_vec(&view).map_err(|e| Fehler::Satz(e.to_string()))?;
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
    // Chapter 40: PDF text and XML show the same values. The XML files are generated from `summen`;
    // here it is checked that the text is shown.
    let text = text.split_whitespace().collect::<Vec<_>>().join(" ");
    let gruppiert = b
        .nummer
        .parse::<ppc_beleg::Belegnummer>()
        .map(|n| n.zahlungsreferenz_gruppiert())
        .unwrap_or_default();
    let euro = |c| b.sprache.zahl(rechnen::euro(c));
    let mut pflicht = vec![b.nummer.clone()];
    if b.art != Art::Auftragsbestaetigung {
        pflicht.push(gruppiert);
    }
    if b.art.mit_preisen() {
        pflicht.push(format!("{} €", euro(summen.zahlbar)));
    }
    if b.art.ist_rechnung() {
        pflicht.push(euro(summen.netto));
        pflicht.push(euro(summen.brutto));
        pflicht.extend(summen.steuern.iter().map(|t| euro(t.betrag)));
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
