// Co-author: OpenAI Codex
//! E-bill Factur-X 1.0 or . ZUGFeRD 2 in profile EN 16931 (UN/CEFACT Cross Industry Invoice D16B).
//! Is used as `factur-x.xml` embedded in PDF/A-3b; readable by recipients throughout the EU (Ch.
//! 12).

use jiff::civil::Date;

use crate::modell::{Art, Beleg, Kategorie, Partei, Zahlart};
use crate::rechnen::{Summen, dezimal, menge, prozent};
use crate::xml::Xml;
use crate::zahlungsreferenz;

pub const RSM: &str = "urn:un:unece:uncefact:data:standard:CrossIndustryInvoice:100";
pub const RAM: &str =
    "urn:un:unece:uncefact:data:standard:ReusableAggregateBusinessInformationEntity:100";
pub const UDT: &str = "urn:un:unece:uncefact:data:standard:UnqualifiedDataType:100";
pub const QDT: &str = "urn:un:unece:uncefact:data:standard:QualifiedDataType:100";

/// The profile identifier EN 16931 (BT-24).
pub const PROFIL: &str = "urn:cen.eu:en16931:2017";

fn datum(d: Date) -> String {
    d.strftime("%Y%m%d").to_string()
}

fn zeitpunkt(x: &mut Xml, tag: &str, d: Date) {
    x.auf(tag, &[]);
    x.text("udt:DateTimeString", &[("format", "102")], &datum(d));
    x.zu();
}

fn partei(x: &mut Xml, tag: &str, p: &Partei, verkaeufer: bool) {
    x.auf(tag, &[]);
    if !verkaeufer {
        x.text_wenn("ram:ID", p.kennung.as_deref());
    }
    x.text("ram:Name", &[], &p.name);
    if verkaeufer && let Some(fn_) = &p.kennung {
        x.auf("ram:SpecifiedLegalOrganization", &[]);
        x.text("ram:ID", &[], fn_);
        x.zu();
    }
    x.auf("ram:PostalTradeAddress", &[]);
    x.text("ram:PostcodeCode", &[], &p.plz);
    x.text_wenn("ram:LineOne", Some(&p.strasse));
    x.text_wenn("ram:LineTwo", Some(&p.zusatz));
    x.text("ram:CityName", &[], &p.ort);
    x.text("ram:CountryID", &[], &p.land);
    x.zu();
    if let Some(m) = &p.email {
        x.auf("ram:URIUniversalCommunication", &[]);
        x.text("ram:URIID", &[("schemeID", "EM")], m);
        x.zu();
    }
    if let Some(u) = &p.uid {
        x.auf("ram:SpecifiedTaxRegistration", &[]);
        x.text("ram:ID", &[("schemeID", "VA")], u);
        x.zu();
    }
    x.zu();
}

/// Place of delivery (BG-13): only name and address (CII-SR-313, CII-SR-314).
fn lieferort(x: &mut Xml, p: &Partei) {
    x.auf("ram:ShipToTradeParty", &[]);
    x.text("ram:Name", &[], &p.name);
    x.auf("ram:PostalTradeAddress", &[]);
    x.text("ram:PostcodeCode", &[], &p.plz);
    x.text_wenn("ram:LineOne", Some(&p.strasse));
    x.text_wenn("ram:LineTwo", Some(&p.zusatz));
    x.text("ram:CityName", &[], &p.ort);
    x.text("ram:CountryID", &[], &p.land);
    x.zu();
    x.zu();
}

fn steuer_kat(x: &mut Xml, k: Kategorie, satz: u32) {
    x.text("ram:CategoryCode", &[], k.code());
    if let Some(c) = k.vatex() {
        x.text("ram:ExemptionReasonCode", &[], c);
    }
    x.text("ram:RateApplicablePercent", &[], &prozent(satz));
}

/// Building `factur-x.xml`. Only for invoice and credit.
pub fn erzeugen(b: &Beleg, s: &Summen) -> String {
    let mut x = Xml::neu();
    x.auf(
        "rsm:CrossIndustryInvoice",
        &[
            ("xmlns:rsm", RSM),
            ("xmlns:ram", RAM),
            ("xmlns:udt", UDT),
            ("xmlns:qdt", QDT),
        ],
    );
    x.auf("rsm:ExchangedDocumentContext", &[]);
    x.auf("ram:GuidelineSpecifiedDocumentContextParameter", &[]);
    x.text("ram:ID", &[], PROFIL);
    x.zu();
    x.zu();

    x.auf("rsm:ExchangedDocument", &[]);
    x.text("ram:ID", &[], &b.nummer);
    x.text(
        "ram:TypeCode",
        &[],
        if b.art == Art::Gutschrift {
            "381"
        } else {
            "380"
        },
    );
    zeitpunkt(&mut x, "ram:IssueDateTime", b.datum);
    for h in &b.hinweise {
        x.auf("ram:IncludedNote", &[]);
        x.text("ram:Content", &[], h);
        x.zu();
    }
    x.zu();

    x.auf("rsm:SupplyChainTradeTransaction", &[]);
    for (p, z) in b.positionen.iter().zip(&s.zeilen) {
        x.auf("ram:IncludedSupplyChainTradeLineItem", &[]);
        x.auf("ram:AssociatedDocumentLineDocument", &[]);
        x.text("ram:LineID", &[], &p.nr.to_string());
        if !p.seriennummern.is_empty() {
            x.auf("ram:IncludedNote", &[]);
            x.text(
                "ram:Content",
                &[],
                &format!(
                    "{}: {}",
                    b.sprache.w("Seriennummern", "Serial numbers"),
                    p.seriennummern.join(", ")
                ),
            );
            x.zu();
        }
        x.zu();
        x.auf("ram:SpecifiedTradeProduct", &[]);
        x.text_wenn("ram:SellerAssignedID", Some(&p.artikelnummer));
        x.text("ram:Name", &[], &p.bezeichnung);
        x.zu();
        x.auf("ram:SpecifiedLineTradeAgreement", &[]);
        x.auf("ram:NetPriceProductTradePrice", &[]);
        x.text("ram:ChargeAmount", &[], &dezimal(p.einzelpreis));
        x.zu();
        x.zu();
        x.auf("ram:SpecifiedLineTradeDelivery", &[]);
        x.text(
            "ram:BilledQuantity",
            &[("unitCode", &p.einheit)],
            &menge(p.menge),
        );
        x.zu();
        x.auf("ram:SpecifiedLineTradeSettlement", &[]);
        x.auf("ram:ApplicableTradeTax", &[]);
        x.text("ram:TypeCode", &[], "VAT");
        x.text("ram:CategoryCode", &[], p.steuer.kategorie.code());
        x.text("ram:RateApplicablePercent", &[], &prozent(p.steuer.satz));
        x.zu();
        if let Some(zr) = p.zeitraum {
            x.auf("ram:BillingSpecifiedPeriod", &[]);
            zeitpunkt(&mut x, "ram:StartDateTime", zr.von);
            zeitpunkt(&mut x, "ram:EndDateTime", zr.bis);
            x.zu();
        }
        if p.rabatt != 0 {
            x.auf("ram:SpecifiedTradeAllowanceCharge", &[]);
            x.auf("ram:ChargeIndicator", &[]);
            x.text("udt:Indicator", &[], "false");
            x.zu();
            x.text("ram:ActualAmount", &[], &dezimal(p.rabatt));
            x.text(
                "ram:Reason",
                &[],
                if p.rabatt_grund.is_empty() {
                    b.sprache.w("Rabatt", "Discount")
                } else {
                    &p.rabatt_grund
                },
            );
            x.zu();
        }
        x.auf("ram:SpecifiedTradeSettlementLineMonetarySummation", &[]);
        x.text("ram:LineTotalAmount", &[], &dezimal(z.betrag));
        x.zu();
        x.zu();
        x.zu();
    }

    x.auf("ram:ApplicableHeaderTradeAgreement", &[]);
    x.text_wenn("ram:BuyerReference", b.kunden_referenz.as_deref());
    partei(&mut x, "ram:SellerTradeParty", &b.verkaeufer.partei, true);
    partei(&mut x, "ram:BuyerTradeParty", &b.kaeufer, false);
    if let Some(r) = &b.kunden_referenz {
        x.auf("ram:BuyerOrderReferencedDocument", &[]);
        x.text("ram:IssuerAssignedID", &[], r);
        x.zu();
    }
    x.zu();

    x.auf("ram:ApplicableHeaderTradeDelivery", &[]);
    if let Some(l) = crate::lieferziel(b) {
        lieferort(&mut x, &l);
    }
    if let Some(d) = b.leistungsdatum {
        x.auf("ram:ActualDeliverySupplyChainEvent", &[]);
        zeitpunkt(&mut x, "ram:OccurrenceDateTime", d);
        x.zu();
    }
    x.zu();

    x.auf("ram:ApplicableHeaderTradeSettlement", &[]);
    let zahlung = b.zahlung.as_ref();
    let lastschrift = zahlung.filter(|z| z.zahlart == Zahlart::Lastschrift);
    if let Some(g) = lastschrift.and_then(|z| z.glaeubiger_id.as_deref()) {
        x.text("ram:CreditorReferenceID", &[], g);
    }
    if b.art != Art::Gutschrift {
        x.text_wenn(
            "ram:PaymentReference",
            zahlungsreferenz(&b.nummer).as_deref(),
        );
    }
    x.text("ram:InvoiceCurrencyCode", &[], &b.waehrung);
    if let Some(z) = zahlung.filter(|_| b.art != Art::Gutschrift) {
        x.auf("ram:SpecifiedTradeSettlementPaymentMeans", &[]);
        match z.zahlart {
            Zahlart::Ueberweisung => {
                x.text("ram:TypeCode", &[], "58");
                x.auf("ram:PayeePartyCreditorFinancialAccount", &[]);
                x.text("ram:IBANID", &[], &b.verkaeufer.iban.replace(' ', ""));
                x.zu();
                if !b.payment_bic().is_empty() {
                    x.auf("ram:PayeeSpecifiedCreditorFinancialInstitution", &[]);
                    x.text("ram:BICID", &[], b.payment_bic());
                    x.zu();
                }
            }
            Zahlart::Lastschrift => {
                x.text("ram:TypeCode", &[], "59");
                if let Some(i) = &z.kunden_iban {
                    x.auf("ram:PayerPartyDebtorFinancialAccount", &[]);
                    x.text("ram:IBANID", &[], &i.replace(' ', ""));
                    x.zu();
                }
            }
            Zahlart::Karte => {
                x.text("ram:TypeCode", &[], "48");
            }
        }
        x.zu();
    }
    for t in &s.steuern {
        x.auf("ram:ApplicableTradeTax", &[]);
        x.text("ram:CalculatedAmount", &[], &dezimal(t.betrag));
        x.text("ram:TypeCode", &[], "VAT");
        x.text_wenn("ram:ExemptionReason", t.steuer.kategorie.vermerk(b.sprache));
        x.text("ram:BasisAmount", &[], &dezimal(t.basis));
        steuer_kat(&mut x, t.steuer.kategorie, t.steuer.satz);
        x.zu();
    }
    if let Some(zr) = b.leistungszeitraum {
        x.auf("ram:BillingSpecifiedPeriod", &[]);
        zeitpunkt(&mut x, "ram:StartDateTime", zr.von);
        zeitpunkt(&mut x, "ram:EndDateTime", zr.bis);
        x.zu();
    }
    if let Some(z) = zahlung {
        x.auf("ram:SpecifiedTradePaymentTerms", &[]);
        x.text("ram:Description", &[], &crate::zahlungstext(b, s));
        zeitpunkt(&mut x, "ram:DueDateDateTime", z.faellig);
        if let Some(m) = lastschrift.and_then(|z| z.mandat.as_deref()) {
            x.text("ram:DirectDebitMandateID", &[], m);
        }
        x.zu();
    }
    x.auf("ram:SpecifiedTradeSettlementHeaderMonetarySummation", &[]);
    x.text("ram:LineTotalAmount", &[], &dezimal(s.netto));
    x.text("ram:TaxBasisTotalAmount", &[], &dezimal(s.netto));
    x.text(
        "ram:TaxTotalAmount",
        &[("currencyID", &b.waehrung)],
        &dezimal(s.steuer),
    );
    x.text("ram:GrandTotalAmount", &[], &dezimal(s.brutto));
    if s.bezahlt != 0 {
        x.text("ram:TotalPrepaidAmount", &[], &dezimal(s.bezahlt));
    }
    x.text("ram:DuePayableAmount", &[], &dezimal(s.zahlbar));
    x.zu();
    for r in &b.bezug {
        x.auf("ram:InvoiceReferencedDocument", &[]);
        x.text("ram:IssuerAssignedID", &[], &r.nummer);
        x.auf("ram:FormattedIssueDateTime", &[]);
        x.text("qdt:DateTimeString", &[("format", "102")], &datum(r.datum));
        x.zu();
        x.zu();
    }
    x.zu();
    x.zu();
    x.fertig()
}
