// Co-author: OpenAI Codex
//! E-bill ebInterface 6.1 (Austrian standard, schema
//! `http://www.ebinterface.at/schema/6p1/`). Wird als `ebinterface.xml` in das
//! PDF/A-3b embedded and serves as a relapse for uploading in E-Invoice.gv.at.

use crate::modell::{Art, Beleg, Partei, Sprache, Zahlart};
use crate::rechnen::{Summen, dezimal, menge, prozent};
use crate::xml::Xml;
use crate::zahlungsreferenz;

pub const NAMENSRAUM: &str = "http://www.ebinterface.at/schema/6p1/";

/// Software generating (attribute) `GeneratingSystem`).
pub fn erzeuger() -> String {
    format!("PPCShop ppc-docgen {}", env!("CARGO_PKG_VERSION"))
}

fn adresse(x: &mut Xml, p: &Partei, sp: Sprache) {
    x.auf("Address", &[]);
    x.text("Name", &[], &p.name);
    x.text_wenn("Street", Some(&p.strasse));
    x.text("Town", &[], &p.ort);
    x.text("ZIP", &[], &p.plz);
    x.text(
        "Country",
        &[("CountryCode", &p.land)],
        crate::land_name(&p.land, sp),
    );
    x.text_wenn("Email", p.email.as_deref());
    if !p.zusatz.is_empty() {
        x.text(
            "AdditionalInformation",
            &[("Key", sp.w("Zusatz", "Addition"))],
            &p.zusatz,
        );
    }
    x.zu();
}

/// Builds the ebInterface file. Only for invoice and credit.
pub fn erzeugen(b: &Beleg, s: &Summen) -> String {
    let typ = if b.art == Art::Gutschrift {
        "CreditMemo"
    } else {
        "Invoice"
    };
    let mut x = Xml::neu();
    let titel = format!("{} {}", b.art.titel(b.sprache), b.nummer);
    let erz = erzeuger();
    x.auf(
        "Invoice",
        &[
            ("xmlns", NAMENSRAUM),
            ("GeneratingSystem", &erz),
            ("DocumentType", typ),
            ("InvoiceCurrency", &b.waehrung),
            ("DocumentTitle", &titel),
            ("Language", b.sprache.code()),
        ],
    );
    x.text("InvoiceNumber", &[], &b.nummer);
    x.text("InvoiceDate", &[], &b.datum.to_string());
    for r in &b.bezug {
        x.auf("RelatedDocument", &[]);
        x.text("InvoiceNumber", &[], &r.nummer);
        x.text("InvoiceDate", &[], &r.datum.to_string());
        if r.nummer.starts_with("RE-") {
            x.text("DocumentType", &[], "Invoice");
        }
        x.zu();
    }
    if b.leistungsdatum.is_some() || b.leistungszeitraum.is_some() {
        x.auf("Delivery", &[]);
        if let Some(z) = b.leistungszeitraum {
            x.auf("Period", &[]);
            x.text("FromDate", &[], &z.von.to_string());
            x.text("ToDate", &[], &z.bis.to_string());
            x.zu();
        } else if let Some(d) = b.leistungsdatum {
            x.text("Date", &[], &d.to_string());
        }
        if let Some(l) = crate::lieferziel(b) {
            adresse(&mut x, &l, b.sprache);
        }
        x.zu();
    }
    let v = &b.verkaeufer.partei;
    x.auf("Biller", &[]);
    x.text(
        "VATIdentificationNumber",
        &[],
        v.uid.as_deref().unwrap_or("00000000"),
    );
    if let Some(fn_) = &v.kennung {
        x.text(
            "FurtherIdentification",
            &[("IdentificationType", "FN")],
            fn_,
        );
    }
    adresse(&mut x, v, b.sprache);
    x.zu();
    let k = &b.kaeufer;
    x.auf("InvoiceRecipient", &[]);
    // ebInterface: Recipient without UID (private customer) with ‘00000000
    x.text(
        "VATIdentificationNumber",
        &[],
        k.uid.as_deref().unwrap_or("00000000"),
    );
    if let Some(r) = &b.kunden_referenz {
        x.auf("OrderReference", &[]);
        x.text("OrderID", &[], r);
        x.zu();
    }
    adresse(&mut x, k, b.sprache);
    x.text_wenn("BillersInvoiceRecipientID", k.kennung.as_deref());
    x.zu();

    x.auf("Details", &[]);
    x.auf("ItemList", &[]);
    for (p, z) in b.positionen.iter().zip(&s.zeilen) {
        x.auf("ListLineItem", &[]);
        x.text("PositionNumber", &[], &p.nr.to_string());
        x.text("Description", &[], &p.bezeichnung);
        if !p.artikelnummer.is_empty() {
            x.text(
                "ArticleNumber",
                &[("ArticleNumberType", "BillersArticleNumber")],
                &p.artikelnummer,
            );
        }
        x.text("Quantity", &[("Unit", &p.einheit)], &menge(p.menge));
        x.text("UnitPrice", &[], &dezimal(p.einzelpreis));
        if p.rabatt != 0 {
            x.auf("ReductionAndSurchargeListLineItemDetails", &[]);
            x.auf("ReductionListLineItem", &[]);
            x.text("BaseAmount", &[], &dezimal(z.grund));
            x.text("Amount", &[], &dezimal(p.rabatt));
            x.text_wenn("Comment", Some(&p.rabatt_grund));
            x.zu();
            x.zu();
        }
        if let Some(zr) = p.zeitraum {
            x.auf("Delivery", &[]);
            x.auf("Period", &[]);
            x.text("FromDate", &[], &zr.von.to_string());
            x.text("ToDate", &[], &zr.bis.to_string());
            x.zu();
            x.zu();
        }
        for sn in &p.seriennummern {
            x.text(
                "AdditionalInformation",
                &[("Key", b.sprache.w("Seriennummer", "Serial number"))],
                sn,
            );
        }
        x.auf("TaxItem", &[]);
        x.text("TaxableAmount", &[], &dezimal(z.betrag));
        x.text(
            "TaxPercent",
            &[("TaxCategoryCode", p.steuer.kategorie.code())],
            &prozent(p.steuer.satz),
        );
        x.zu();
        x.text("LineItemAmount", &[], &dezimal(z.betrag));
        x.zu();
    }
    x.zu();
    x.zu();

    x.auf("Tax", &[]);
    for t in &s.steuern {
        x.auf("TaxItem", &[]);
        x.text("TaxableAmount", &[], &dezimal(t.basis));
        x.text(
            "TaxPercent",
            &[("TaxCategoryCode", t.steuer.kategorie.code())],
            &prozent(t.steuer.satz),
        );
        x.text("TaxAmount", &[], &dezimal(t.betrag));
        x.text_wenn("Comment", t.steuer.kategorie.vermerk(b.sprache));
        x.zu();
    }
    x.zu();
    x.text("TotalGrossAmount", &[], &dezimal(s.brutto));
    if s.bezahlt != 0 {
        x.text("PrepaidAmount", &[], &dezimal(s.bezahlt));
    }
    x.text("PayableAmount", &[], &dezimal(s.zahlbar));

    if let Some(zahlung) = &b.zahlung {
        x.auf("PaymentMethod", &[]);
        let referenz = zahlungsreferenz(&b.nummer);
        if b.art == Art::Gutschrift {
            x.text(
                "Comment",
                &[],
                b.sprache.w(
                    "Gutschrift: Betrag wird erstattet",
                    "Credit note: amount will be refunded",
                ),
            );
            x.leer("NoPayment");
        } else if s.zahlbar <= 0 {
            x.text(
                "Comment",
                &[],
                b.sprache.w("bereits bezahlt", "already paid"),
            );
            x.leer("NoPayment");
        } else {
            match zahlung.zahlart {
                Zahlart::Ueberweisung => {
                    x.text("Comment", &[], b.sprache.w("Überweisung", "Bank transfer"));
                    x.auf("UniversalBankTransaction", &[]);
                    x.auf("BeneficiaryAccount", &[]);
                    x.text_wenn("BankName", Some(&b.verkaeufer.bank));
                    if !b.payment_bic().is_empty() {
                        x.text("BIC", &[], b.payment_bic());
                    }
                    x.text("IBAN", &[], &b.verkaeufer.iban.replace(' ', ""));
                    x.text("BankAccountOwner", &[], &v.name);
                    x.zu();
                    x.text_wenn("PaymentReference", referenz.as_deref());
                    x.zu();
                }
                Zahlart::Lastschrift => {
                    x.text(
                        "Comment",
                        &[],
                        b.sprache.w("SEPA-Lastschrift", "SEPA direct debit"),
                    );
                    x.auf("SEPADirectDebit", &[]);
                    x.text("Type", &[], if k.uid.is_some() { "B2B" } else { "B2C" });
                    x.text_wenn("IBAN", zahlung.kunden_iban.as_deref());
                    x.text_wenn("CreditorID", zahlung.glaeubiger_id.as_deref());
                    x.text_wenn("MandateReference", zahlung.mandat.as_deref());
                    x.text("DebitCollectionDate", &[], &zahlung.faellig.to_string());
                    x.zu();
                }
                Zahlart::Karte => {
                    x.text("Comment", &[], b.sprache.w("Kartenzahlung", "Card payment"));
                    x.leer("OtherPayment");
                }
            }
        }
        x.zu();
        x.auf("PaymentConditions", &[]);
        x.text("DueDate", &[], &zahlung.faellig.to_string());
        if let Some(sk) = &s.skonto {
            x.auf("Discount", &[]);
            x.text("PaymentDate", &[], &sk.bis.to_string());
            x.text("BaseAmount", &[], &dezimal(s.zahlbar));
            x.text("Percentage", &[], &prozent(sk.prozent));
            x.text("Amount", &[], &dezimal(sk.betrag));
            x.zu();
        }
        x.zu();
    }
    if !b.hinweise.is_empty() {
        x.text("Comment", &[], &b.hinweise.join("\n"));
    }
    x.fertig()
}
