// Co-author: OpenAI Codex
//! E-billing Peppol BIS Billing 3.0 (OASIS UBL 2.1, EN 16931). Not embedded, but via the Peppol
//! access point (ecosio, later `ppc-peppol`) sent to public authorities and companies in the Peppol
//! directory (Ch. 12, BEL-07, BEL-08).

use crate::modell::{Art, Beleg, Kategorie, Partei, Sprache, Zahlart};
use crate::rechnen::{Summen, dezimal, menge, prozent};
use crate::xml::Xml;
use crate::zahlungsreferenz;

pub const CAC: &str = "urn:oasis:names:specification:ubl:schema:xsd:CommonAggregateComponents-2";
pub const CBC: &str = "urn:oasis:names:specification:ubl:schema:xsd:CommonBasicComponents-2";
pub const INVOICE: &str = "urn:oasis:names:specification:ubl:schema:xsd:Invoice-2";
pub const CREDIT_NOTE: &str = "urn:oasis:names:specification:ubl:schema:xsd:CreditNote-2";

pub const CUSTOMIZATION: &str =
    "urn:cen.eu:en16931:2017#compliant#urn:fdc:peppol.eu:2017:poacc:billing:3.0";
pub const PROFILE: &str = "urn:fdc:peppol.eu:2017:poacc:billing:01:1.0";

/// Missing information for Peppol.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum UblFehler {
    /// Peppol requires an electronic address (BT-34, BT-49).
    KeinEndpunkt(&'static str),
    /// Peppol requires order mark or order reference (PEPPOL-EN16931-R003).
    KeineReferenz,
}

impl std::fmt::Display for UblFehler {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::KeinEndpunkt(w) => write!(f, "Peppol: elektronische Adresse fehlt ({w})"),
            Self::KeineReferenz => write!(f, "Peppol: Bestellzeichen des Kunden fehlt"),
        }
    }
}

impl std::error::Error for UblFehler {}

/// Peppol endpoint: `Schema:Wert` from `peppol`, otherwise the e-mail address (EAS) `EM`).
fn endpunkt(p: &Partei) -> Option<(String, String)> {
    if let Some((schema, wert)) = p.peppol.as_deref().and_then(|e| e.split_once(':')) {
        return Some((schema.into(), wert.into()));
    }
    p.email.as_ref().map(|m| ("EM".into(), m.clone()))
}

fn partei(x: &mut Xml, tag: &str, p: &Partei, wer: &'static str) -> Result<(), UblFehler> {
    let (schema, wert) = endpunkt(p).ok_or(UblFehler::KeinEndpunkt(wer))?;
    x.auf(tag, &[]);
    x.auf("cac:Party", &[]);
    x.text("cbc:EndpointID", &[("schemeID", &schema)], &wert);
    if wer == "Käufer"
        && let Some(k) = &p.kennung
    {
        x.auf("cac:PartyIdentification", &[]);
        x.text("cbc:ID", &[], k);
        x.zu();
    }
    x.auf("cac:PartyName", &[]);
    x.text("cbc:Name", &[], &p.name);
    x.zu();
    adresse(x, "cac:PostalAddress", p);
    if let Some(u) = &p.uid {
        x.auf("cac:PartyTaxScheme", &[]);
        x.text("cbc:CompanyID", &[], u);
        x.auf("cac:TaxScheme", &[]);
        x.text("cbc:ID", &[], "VAT");
        x.zu();
        x.zu();
    }
    x.auf("cac:PartyLegalEntity", &[]);
    x.text("cbc:RegistrationName", &[], &p.name);
    if wer == "Verkäufer" {
        x.text_wenn("cbc:CompanyID", p.kennung.as_deref());
    }
    x.zu();
    if let Some(m) = &p.email {
        x.auf("cac:Contact", &[]);
        x.text("cbc:ElectronicMail", &[], m);
        x.zu();
    }
    x.zu();
    x.zu();
    Ok(())
}

fn adresse(x: &mut Xml, tag: &str, p: &Partei) {
    x.auf(tag, &[]);
    x.text_wenn("cbc:StreetName", Some(&p.strasse));
    x.text_wenn("cbc:AdditionalStreetName", Some(&p.zusatz));
    x.text("cbc:CityName", &[], &p.ort);
    x.text("cbc:PostalZone", &[], &p.plz);
    x.auf("cac:Country", &[]);
    x.text("cbc:IdentificationCode", &[], &p.land);
    x.zu();
    x.zu();
}

fn kategorie(x: &mut Xml, tag: &str, k: Kategorie, satz: u32, grund: Option<Sprache>) {
    x.auf(tag, &[]);
    x.text("cbc:ID", &[], k.code());
    x.text("cbc:Percent", &[], &prozent(satz));
    if let Some(sprache) = grund {
        x.text_wenn("cbc:TaxExemptionReasonCode", k.vatex());
        x.text_wenn("cbc:TaxExemptionReason", k.vermerk(sprache));
    }
    x.auf("cac:TaxScheme", &[]);
    x.text("cbc:ID", &[], "VAT");
    x.zu();
    x.zu();
}

/// Builds the Peppol file (`Invoice` ==References== `CreditNote`).
pub fn erzeugen(b: &Beleg, s: &Summen) -> Result<String, UblFehler> {
    let gutschrift = b.art == Art::Gutschrift;
    let cur = [("currencyID", b.waehrung.as_str())];
    let mut x = Xml::neu();
    x.auf(
        if gutschrift { "CreditNote" } else { "Invoice" },
        &[
            ("xmlns", if gutschrift { CREDIT_NOTE } else { INVOICE }),
            ("xmlns:cac", CAC),
            ("xmlns:cbc", CBC),
        ],
    );
    x.text("cbc:CustomizationID", &[], CUSTOMIZATION);
    x.text("cbc:ProfileID", &[], PROFILE);
    x.text("cbc:ID", &[], &b.nummer);
    x.text("cbc:IssueDate", &[], &b.datum.to_string());
    if !gutschrift && let Some(z) = &b.zahlung {
        x.text("cbc:DueDate", &[], &z.faellig.to_string());
    }
    x.text(
        if gutschrift {
            "cbc:CreditNoteTypeCode"
        } else {
            "cbc:InvoiceTypeCode"
        },
        &[],
        if gutschrift { "381" } else { "380" },
    );
    for h in &b.hinweise {
        x.text("cbc:Note", &[], h);
    }
    x.text("cbc:DocumentCurrencyCode", &[], &b.waehrung);
    let referenz = b
        .kunden_referenz
        .as_deref()
        .ok_or(UblFehler::KeineReferenz)?;
    x.text("cbc:BuyerReference", &[], referenz);
    if let Some(zr) = b.leistungszeitraum {
        x.auf("cac:InvoicePeriod", &[]);
        x.text("cbc:StartDate", &[], &zr.von.to_string());
        x.text("cbc:EndDate", &[], &zr.bis.to_string());
        x.zu();
    }
    x.auf("cac:OrderReference", &[]);
    x.text("cbc:ID", &[], referenz);
    x.zu();
    for r in &b.bezug {
        x.auf("cac:BillingReference", &[]);
        x.auf("cac:InvoiceDocumentReference", &[]);
        x.text("cbc:ID", &[], &r.nummer);
        x.text("cbc:IssueDate", &[], &r.datum.to_string());
        x.zu();
        x.zu();
    }
    partei(
        &mut x,
        "cac:AccountingSupplierParty",
        &b.verkaeufer.partei,
        "Verkäufer",
    )?;
    partei(&mut x, "cac:AccountingCustomerParty", &b.kaeufer, "Käufer")?;
    let ziel = crate::lieferziel(b);
    if b.leistungsdatum.is_some() || ziel.is_some() {
        x.auf("cac:Delivery", &[]);
        if let Some(d) = b.leistungsdatum {
            x.text("cbc:ActualDeliveryDate", &[], &d.to_string());
        }
        if let Some(l) = &ziel {
            x.auf("cac:DeliveryLocation", &[]);
            adresse(&mut x, "cac:Address", l);
            x.zu();
            x.auf("cac:DeliveryParty", &[]);
            x.auf("cac:PartyName", &[]);
            x.text("cbc:Name", &[], &l.name);
            x.zu();
            x.zu();
        }
        x.zu();
    }
    if let Some(z) = b.zahlung.as_ref().filter(|_| !gutschrift) {
        x.auf("cac:PaymentMeans", &[]);
        let code = match z.zahlart {
            Zahlart::Ueberweisung => "58",
            Zahlart::Lastschrift => "59",
            Zahlart::Karte => "48",
        };
        x.text("cbc:PaymentMeansCode", &[], code);
        x.text_wenn("cbc:PaymentID", zahlungsreferenz(&b.nummer).as_deref());
        match z.zahlart {
            Zahlart::Ueberweisung => {
                x.auf("cac:PayeeFinancialAccount", &[]);
                x.text("cbc:ID", &[], &b.verkaeufer.iban.replace(' ', ""));
                x.text("cbc:Name", &[], &b.verkaeufer.partei.name);
                if !b.payment_bic().is_empty() {
                    x.auf("cac:FinancialInstitutionBranch", &[]);
                    x.text("cbc:ID", &[], b.payment_bic());
                    x.zu();
                }
                x.zu();
            }
            Zahlart::Lastschrift => {
                x.auf("cac:PaymentMandate", &[]);
                x.text_wenn("cbc:ID", z.mandat.as_deref());
                if let Some(i) = &z.kunden_iban {
                    x.auf("cac:PayerFinancialAccount", &[]);
                    x.text("cbc:ID", &[], &i.replace(' ', ""));
                    x.zu();
                }
                x.zu();
            }
            Zahlart::Karte => {}
        }
        x.zu();
    }
    if let Some(z) = &b.zahlung {
        x.auf("cac:PaymentTerms", &[]);
        let mut t = crate::zahlungstext(b, s);
        if gutschrift {
            t = format!("{t} {}: {}.", b.sprache.w("Fällig", "Due"), z.faellig);
        }
        x.text("cbc:Note", &[], &t);
        x.zu();
    }
    x.auf("cac:TaxTotal", &[]);
    x.text("cbc:TaxAmount", &cur, &dezimal(s.steuer));
    for t in &s.steuern {
        x.auf("cac:TaxSubtotal", &[]);
        x.text("cbc:TaxableAmount", &cur, &dezimal(t.basis));
        x.text("cbc:TaxAmount", &cur, &dezimal(t.betrag));
        kategorie(
            &mut x,
            "cac:TaxCategory",
            t.steuer.kategorie,
            t.steuer.satz,
            Some(b.sprache),
        );
        x.zu();
    }
    x.zu();
    x.auf("cac:LegalMonetaryTotal", &[]);
    x.text("cbc:LineExtensionAmount", &cur, &dezimal(s.netto));
    x.text("cbc:TaxExclusiveAmount", &cur, &dezimal(s.netto));
    x.text("cbc:TaxInclusiveAmount", &cur, &dezimal(s.brutto));
    if s.bezahlt != 0 {
        x.text("cbc:PrepaidAmount", &cur, &dezimal(s.bezahlt));
    }
    x.text("cbc:PayableAmount", &cur, &dezimal(s.zahlbar));
    x.zu();
    for (p, z) in b.positionen.iter().zip(&s.zeilen) {
        x.auf(
            if gutschrift {
                "cac:CreditNoteLine"
            } else {
                "cac:InvoiceLine"
            },
            &[],
        );
        x.text("cbc:ID", &[], &p.nr.to_string());
        if !p.seriennummern.is_empty() {
            x.text(
                "cbc:Note",
                &[],
                &format!(
                    "{}: {}",
                    b.sprache.w("Seriennummern", "Serial numbers"),
                    p.seriennummern.join(", ")
                ),
            );
        }
        x.text(
            if gutschrift {
                "cbc:CreditedQuantity"
            } else {
                "cbc:InvoicedQuantity"
            },
            &[("unitCode", &p.einheit)],
            &menge(p.menge),
        );
        x.text("cbc:LineExtensionAmount", &cur, &dezimal(z.betrag));
        if let Some(zr) = p.zeitraum {
            x.auf("cac:InvoicePeriod", &[]);
            x.text("cbc:StartDate", &[], &zr.von.to_string());
            x.text("cbc:EndDate", &[], &zr.bis.to_string());
            x.zu();
        }
        if p.rabatt != 0 {
            x.auf("cac:AllowanceCharge", &[]);
            x.text("cbc:ChargeIndicator", &[], "false");
            x.text(
                "cbc:AllowanceChargeReason",
                &[],
                if p.rabatt_grund.is_empty() {
                    b.sprache.w("Rabatt", "Discount")
                } else {
                    &p.rabatt_grund
                },
            );
            x.text("cbc:Amount", &cur, &dezimal(p.rabatt));
            x.zu();
        }
        x.auf("cac:Item", &[]);
        x.text("cbc:Name", &[], &p.bezeichnung);
        if !p.artikelnummer.is_empty() {
            x.auf("cac:SellersItemIdentification", &[]);
            x.text("cbc:ID", &[], &p.artikelnummer);
            x.zu();
        }
        kategorie(
            &mut x,
            "cac:ClassifiedTaxCategory",
            p.steuer.kategorie,
            p.steuer.satz,
            None,
        );
        x.zu();
        x.auf("cac:Price", &[]);
        x.text("cbc:PriceAmount", &cur, &dezimal(p.einzelpreis));
        x.zu();
        x.zu();
    }
    Ok(x.fertig())
}
