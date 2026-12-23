// Co-author: OpenAI Codex
//! Documents without database (BEL-02, BEL-06, BEL-07; chaps. 12 and 40): mandatory information,
//! calculation check, embedded e-bill, same values in PDF and XML, Peppol file, reproducibility.
//!
//! The check with veraPDF, XML Schema and Schematron makes `ci/belege-pruefen.sh` (Java), here is
//! only examined what Rust can see for himself.

#![allow(clippy::unwrap_used)]

use jiff::civil::date;
use ppc_docgen::beispiel;
use ppc_docgen::modell::*;
use ppc_docgen::rechnen::dezimal;
use ppc_docgen::{Fehler, erzeugen, rechnen};

fn mit_nummer(mut b: Beleg, n: u32) -> Beleg {
    b.nummer = format!("{}-{}-{:06}", b.art.kreis(), b.datum.year(), n);
    b
}

fn maengel(b: &Beleg) -> Vec<String> {
    match erzeugen(b) {
        Err(Fehler::Pflicht(m)) => m.iter().map(|x| x.feld.clone()).collect(),
        Err(e) => panic!("anderer Fehler: {e}"),
        Ok(_) => Vec::new(),
    }
}

/// Eingebettete Dateien eines PDFs: (Name, AFRelationship, Subtype, Inhalt).
fn anhaenge(pdf: &[u8]) -> Vec<(String, String, String, Vec<u8>)> {
    let doc = lopdf::Document::load_mem(pdf).unwrap();
    let mut aus = Vec::new();
    let katalog = doc.catalog().unwrap();
    let af = katalog.get(b"AF").unwrap();
    let liste = match af {
        lopdf::Object::Array(a) => a.clone(),
        lopdf::Object::Reference(r) => doc.get_object(*r).unwrap().as_array().unwrap().clone(),
        _ => panic!("AF"),
    };
    for o in liste {
        let spec = doc
            .get_object(o.as_reference().unwrap())
            .unwrap()
            .as_dict()
            .unwrap();
        let name = String::from_utf8_lossy(match spec.get(b"UF").unwrap() {
            lopdf::Object::String(s, _) => s,
            _ => panic!("UF"),
        })
        .to_string();
        let rel = String::from_utf8_lossy(spec.get(b"AFRelationship").unwrap().as_name().unwrap())
            .to_string();
        let ef = spec.get(b"EF").unwrap().as_dict().unwrap();
        let strom = doc
            .get_object(ef.get(b"F").unwrap().as_reference().unwrap())
            .unwrap()
            .as_stream()
            .unwrap();
        let sub = String::from_utf8_lossy(strom.dict.get(b"Subtype").unwrap().as_name().unwrap())
            .to_string();
        let inhalt = strom
            .decompressed_content()
            .unwrap_or_else(|_| strom.content.clone());
        aus.push((name, rel, sub, inhalt));
    }
    aus
}

fn text_von(a: &ppc_docgen::Ausgabe) -> String {
    a.text.clone()
}

fn xml_wert(xml: &[u8], tag: &str) -> Vec<String> {
    let t = std::str::from_utf8(xml).unwrap();
    let d = roxmltree::Document::parse(t).unwrap();
    d.descendants()
        .filter(|n| n.tag_name().name() == tag)
        .map(|n| n.text().unwrap_or_default().to_string())
        .collect()
}

#[test]
fn bel_02_alle_belegarten_entstehen_als_pdf_a3() {
    let alle = beispiel::alle();
    let arten: std::collections::HashSet<Art> = alle.iter().map(|b| b.art).collect();
    assert_eq!(arten.len(), 6, "alle sechs Belegarten");
    for b in alle {
        let a = erzeugen(&b).unwrap_or_else(|e| panic!("{}: {e}", b.nummer));
        let pdf = &a.pdf.inhalt;
        assert!(pdf.starts_with(b"%PDF-1.7"), "{}", b.nummer);
        let s = String::from_utf8_lossy(pdf);
        assert!(s.contains("<pdfaid:part>3</pdfaid:part>"));
        assert!(s.contains("<pdfaid:conformance>B</pdfaid:conformance>"));
        assert_eq!(a.pdf.name, format!("{}.pdf", b.nummer));
        assert!(a.vorlage.starts_with("beleg-3@"));
        if b.art.ist_rechnung() {
            assert!(s.contains("<fx:ConformanceLevel>EN 16931</fx:ConformanceLevel>"));
            assert!(s.contains("<pdfaSchema:prefix>fx</pdfaSchema:prefix>"));
            let an = anhaenge(pdf);
            let mut namen: Vec<&str> = an.iter().map(|x| x.0.as_str()).collect();
            namen.sort_unstable();
            assert_eq!(namen, ["ebinterface.xml", "factur-x.xml"], "{}", b.nummer);
            for (name, rel, sub, inhalt) in an {
                assert_eq!(rel, "Alternative");
                assert_eq!(sub, "text/xml");
                let x = a.xml.iter().find(|x| x.name == name).unwrap();
                assert_eq!(inhalt, x.inhalt, "{name} im PDF = erzeugte Datei");
            }
        } else {
            assert!(a.xml.is_empty());
            assert!(!s.contains("factur-x"));
        }
    }
}

#[test]
fn gleiche_daten_gleiche_bytes() {
    let b = beispiel::alle().remove(0);
    let a1 = erzeugen(&b).unwrap();
    let a2 = erzeugen(&b).unwrap();
    assert_eq!(a1.pdf.sha256, a2.pdf.sha256, "reproduzierbar");
    let mut c = b.clone();
    c.positionen[1].menge = 4000;
    assert_ne!(erzeugen(&c).unwrap().pdf.sha256, a1.pdf.sha256);
}

#[test]
fn bel_06_pdf_text_und_xml_zeigen_dieselben_werte() {
    for b in beispiel::alle()
        .into_iter()
        .filter(|b| b.art.ist_rechnung())
    {
        let a = erzeugen(&b).unwrap();
        let s = &a.summen;
        let text = text_von(&a);
        let flach: String = text.split_whitespace().collect::<Vec<_>>().join(" ");
        assert!(flach.contains(&b.nummer), "{}: Nummer im Text", b.nummer);
        let euro = ppc_docgen::rechnen::euro;
        for wert in [euro(s.netto), euro(s.brutto), euro(s.zahlbar)] {
            assert!(
                flach.contains(&wert),
                "{}: {wert} fehlt im PDF-Text",
                b.nummer
            );
        }
        let ebi = &a
            .xml
            .iter()
            .find(|x| x.name == "ebinterface.xml")
            .unwrap()
            .inhalt;
        let cii = &a
            .xml
            .iter()
            .find(|x| x.name == "factur-x.xml")
            .unwrap()
            .inhalt;
        assert_eq!(xml_wert(ebi, "PayableAmount"), [dezimal(s.zahlbar)]);
        assert_eq!(xml_wert(ebi, "TotalGrossAmount"), [dezimal(s.brutto)]);
        assert_eq!(xml_wert(ebi, "InvoiceNumber")[0], b.nummer);
        assert_eq!(xml_wert(cii, "DuePayableAmount"), [dezimal(s.zahlbar)]);
        assert_eq!(xml_wert(cii, "GrandTotalAmount"), [dezimal(s.brutto)]);
        assert_eq!(xml_wert(cii, "TaxTotalAmount"), [dezimal(s.steuer)]);
        assert_eq!(
            xml_wert(cii, "LineTotalAmount").last().unwrap(),
            &dezimal(s.netto)
        );
        let ubl = ppc_docgen::ubl::erzeugen(&b, s);
        if let Ok(u) = ubl {
            assert_eq!(
                xml_wert(u.as_bytes(), "PayableAmount"),
                [dezimal(s.zahlbar)]
            );
            assert_eq!(
                xml_wert(u.as_bytes(), "TaxInclusiveAmount"),
                [dezimal(s.brutto)]
            );
        }
        // Payment reference MOD 97 in XML and PDF.
        let r = ppc_docgen::zahlungsreferenz(&b.nummer).unwrap();
        if b.art == Art::Rechnung {
            assert_eq!(xml_wert(cii, "PaymentReference"), std::slice::from_ref(&r));
            let g = b
                .nummer
                .parse::<ppc_beleg::Belegnummer>()
                .unwrap()
                .zahlungsreferenz_gruppiert();
            assert!(
                flach.contains(&g),
                "{}: Zahlungsreferenz {g} im PDF",
                b.nummer
            );
        }
    }
}

#[test]
fn payment_reference_excludes_order_confirmation() {
    for b in beispiel::alle() {
        let a = erzeugen(&b).unwrap();
        let flach: String = text_von(&a)
            .split_whitespace()
            .collect::<Vec<_>>()
            .join(" ");
        let g = b
            .nummer
            .parse::<ppc_beleg::Belegnummer>()
            .unwrap()
            .zahlungsreferenz_gruppiert();
        if b.art == Art::Auftragsbestaetigung {
            assert!(!flach.contains(&g));
            for term in [
                "IBAN",
                "BIC",
                "Skonto",
                "Überweisung",
                "Zahlung",
                "Zahlen mit Code",
                "Banking-App",
                "Zu zahlen",
            ] {
                assert!(!flach.contains(term), "{term}");
            }
            assert!(flach.contains("Auftragssumme"));
        } else {
            assert!(flach.contains(&g), "{}: {g}", b.nummer);
        }
    }
}

#[test]
fn steuer_je_satz_und_rundung() {
    let mut b = beispiel::rechnung();
    b.nummer = "RE-2027-000009".into();
    // 3 × 0,333 € zu 20 % und 1 × 9,99 € zu 10 %: Steuer auf die Summe je Satz.
    let mut p1 = b.positionen[1].clone();
    p1.nr = 1;
    p1.menge = 3000;
    p1.einzelpreis = 33;
    let mut p2 = p1.clone();
    p2.nr = 2;
    p2.menge = 1000;
    p2.einzelpreis = 999;
    p2.steuer = Steuer {
        kategorie: Kategorie::S,
        satz: 1000,
    };
    let mut p3 = p1.clone();
    p3.nr = 3;
    p3.menge = 1500; // 1,5 × 0,33 = 0,495 → 0,50
    b.positionen = vec![p1, p2, p3];
    let s = rechnen(&b).unwrap();
    assert_eq!(
        s.zeilen.iter().map(|z| z.betrag).collect::<Vec<_>>(),
        [99, 999, 50]
    );
    assert_eq!(s.steuern.len(), 2);
    let s10 = s.steuern.iter().find(|x| x.steuer.satz == 1000).unwrap();
    let s20 = s.steuern.iter().find(|x| x.steuer.satz == 2000).unwrap();
    assert_eq!((s10.basis, s10.betrag), (999, 100)); // 99,9 Cent → 1,00
    assert_eq!((s20.basis, s20.betrag), (149, 30)); // 29,8 Cent → 0,30
    assert_eq!(s.netto, 1148);
    assert_eq!(s.steuer, 130);
    assert_eq!(s.brutto, 1278);
    erzeugen(&b).unwrap();
}

#[test]
fn skonto_und_vorauszahlung() {
    let b = mit_nummer(beispiel::rechnung(), 1);
    let s = rechnen(&b).unwrap();
    let sk = s.skonto.as_ref().unwrap();
    assert_eq!(sk.betrag, (s.zahlbar * 2 + 50) / 100);
    assert_eq!(sk.zahlbar, s.zahlbar - sk.betrag);
    let p = mit_nummer(beispiel::rechnung_privat(), 2);
    let s = rechnen(&p).unwrap();
    assert_eq!(s.brutto, 2_988);
    assert_eq!(s.bezahlt, 2_988);
    assert_eq!(s.zahlbar, 0);
}

#[test]
fn pflichtangaben_fehlen_kein_beleg() {
    let gut = mit_nummer(beispiel::rechnung(), 1);
    assert!(maengel(&gut).is_empty());

    let mut b = gut.clone();
    b.verkaeufer.partei.uid = None;
    assert!(maengel(&b).contains(&"verkaeufer.uid".to_string()));

    let mut b = gut.clone();
    b.leistungsdatum = None;
    assert!(maengel(&b).contains(&"leistungsdatum".to_string()));

    let mut b = gut.clone();
    b.kaeufer.strasse.clear();
    assert!(maengel(&b).contains(&"kaeufer.strasse".to_string()));

    let mut b = gut.clone();
    b.positionen[0].bezeichnung = " ".into();
    assert!(maengel(&b).contains(&"positionen[0].bezeichnung".to_string()));

    let mut b = gut.clone();
    b.nummer = "GU-2027-000001".into();
    assert!(maengel(&b).contains(&"nummer".to_string()));

    let mut b = gut.clone();
    b.nummer = "RE-2026-000001".into();
    assert!(maengel(&b).contains(&"nummer".to_string()), "Jahr");

    let mut b = gut.clone();
    b.positionen[0].steuer.satz = 0;
    assert!(maengel(&b).contains(&"positionen[0].steuer".to_string()));

    // Over 10,000 € gross needs the UID of the recipient.
    let mut b = mit_nummer(beispiel::rechnung_privat(), 2);
    b.positionen[0].menge = 500_000;
    assert!(maengel(&b).contains(&"kaeufer.uid".to_string()));

    // ig Delivery: UID of the consignee and other EU country.
    let mut b = mit_nummer(beispiel::rechnung_ig(), 3);
    assert!(maengel(&b).is_empty());
    b.kaeufer.uid = None;
    assert!(maengel(&b).contains(&"kaeufer.uid".to_string()));
    let mut b = mit_nummer(beispiel::rechnung_ig(), 3);
    b.kaeufer.land = "AT".into();
    assert!(maengel(&b).contains(&"kaeufer.land".to_string()));

    // Credit without original invoice.
    let mut b = mit_nummer(beispiel::gutschrift("RE-2027-000001"), 1);
    b.bezug.clear();
    assert!(maengel(&b).contains(&"bezug".to_string()));

    // Reminder without post, offer without validity.
    let mut b = mit_nummer(beispiel::mahnung("RE-2027-000001"), 1);
    b.mahnung.as_mut().unwrap().posten.clear();
    assert!(maengel(&b).contains(&"mahnung.posten".to_string()));
    let mut b = mit_nummer(beispiel::angebot(), 1);
    b.gueltig_bis = None;
    assert!(maengel(&b).contains(&"gueltig_bis".to_string()));

    // Direct debit without mandate.
    let mut b = mit_nummer(beispiel::rechnung_ig(), 3);
    b.zahlung.as_mut().unwrap().mandat = None;
    assert!(maengel(&b).contains(&"zahlung".to_string()));

    // Unknown model version.
    let mut b = gut;
    b.modell = "beleg/2".into();
    assert!(maengel(&b).contains(&"modell".to_string()));
}

#[test]
fn bel_07_peppol_ubl_rechnung_und_gutschrift() {
    let b = mit_nummer(beispiel::rechnung(), 1);
    let s = rechnen(&b).unwrap();
    let u = ppc_docgen::ubl::erzeugen(&b, &s).unwrap();
    assert!(u.contains(ppc_docgen::ubl::CUSTOMIZATION));
    assert!(u.contains("<cbc:EndpointID schemeID=\"9915\">ATU44653709</cbc:EndpointID>"));
    assert!(u.contains("<cbc:PaymentID>"));
    let g = mit_nummer(beispiel::gutschrift("RE-2027-000001"), 1);
    let sg = rechnen(&g).unwrap();
    let ug = ppc_docgen::ubl::erzeugen(&g, &sg).unwrap();
    assert!(ug.contains(
        "<CreditNote xmlns=\"urn:oasis:names:specification:ubl:schema:xsd:CreditNote-2\""
    ));
    assert!(ug.contains("<cbc:CreditNoteTypeCode>381</cbc:CreditNoteTypeCode>"));
    assert!(ug.contains("<cac:InvoiceDocumentReference>"));
    // No Peppol file without the order mark (PEPPOL-EN16931-R003).
    let p = mit_nummer(beispiel::rechnung_privat(), 2);
    assert_eq!(
        ppc_docgen::ubl::erzeugen(&p, &rechnen(&p).unwrap()),
        Err(ppc_docgen::ubl::UblFehler::KeineReferenz)
    );
}

#[test]
fn ig_lieferung_vermerke_und_lieferland() {
    let b = mit_nummer(beispiel::rechnung_ig(), 3);
    let a = erzeugen(&b).unwrap();
    let text = text_von(&a);
    let flach: String = text.split_whitespace().collect::<Vec<_>>().join(" ");
    assert!(flach.contains("Steuerfreie innergemeinschaftliche Lieferung"));
    assert!(flach.contains("ATU44653709") && flach.contains("DE123456789"));
    let cii = String::from_utf8(a.xml[0].inhalt.clone()).unwrap();
    assert!(cii.contains("<ram:ExemptionReasonCode>VATEX-EU-IC</ram:ExemptionReasonCode>"));
    assert!(
        cii.contains("<ram:ShipToTradeParty>"),
        "BR-IC-12 Lieferland"
    );
    assert!(
        cii.contains("<ram:TypeCode>59</ram:TypeCode>"),
        "Lastschrift"
    );
}

#[test]
fn modell_als_json_hin_und_zurueck() {
    for b in beispiel::alle() {
        let j = serde_json::to_string(&b).unwrap();
        let z: Beleg = serde_json::from_str(&j).unwrap();
        assert_eq!(z, b);
    }
    // Older data without optional fields remains legible.
    let minimal = serde_json::json!({
        "modell": "beleg/1", "art": "lieferschein", "datum": "2027-01-14",
        "verkaeufer": {"partei": {"name": "A", "strasse": "B", "plz": "1", "ort": "C", "land": "AT"}, "iban": "AT61"},
        "kaeufer": {"name": "D", "strasse": "E", "plz": "2", "ort": "F", "land": "AT"}
    });
    let b: Beleg = serde_json::from_value(minimal).unwrap();
    assert_eq!(b.waehrung, "EUR");
    assert_eq!(b.datum, date(2027, 1, 14));
}

#[test]
fn mahnstufe_bestimmt_den_titel() {
    let mut b = mit_nummer(beispiel::mahnung("RE-2027-000001"), 1);
    let t1 = text_von(&erzeugen(&b).unwrap());
    assert!(t1.contains("Zahlungserinnerung"), "{t1}");
    b.mahnung.as_mut().unwrap().stufe = 2;
    let t2 = text_von(&erzeugen(&b).unwrap());
    assert!(
        t2.contains("Mahnung-Nr.") && !t2.contains("Zahlungserinnerung"),
        "{t2}"
    );
}

#[test]
fn domestic_payment_rules() {
    let mut b = beispiel::rechnung();
    b.nummer = "RE-2027-000001".into();
    let a = erzeugen(&b).unwrap();
    assert!(!a.text.contains("BIC"));
    assert!(a.text.contains("rechnung@ppcshop.at"));
    for f in &a.xml {
        assert!(!String::from_utf8_lossy(&f.inhalt).contains("BKAUATWW"));
    }
    let z = b.zahlung.as_mut().unwrap();
    z.skonto.as_mut().unwrap().bis = z.faellig;
    assert!(erzeugen(&b).is_ok());
    b.zahlung.as_mut().unwrap().skonto.as_mut().unwrap().bis = date(2027, 2, 15);
    assert!(matches!(erzeugen(&b), Err(Fehler::Pflicht(_))));
    let mut au = beispiel::auftragsbestaetigung();
    au.nummer = "AU-2027-000001".into();
    au.zahlung = beispiel::rechnung().zahlung;
    assert!(matches!(erzeugen(&au), Err(Fehler::Pflicht(_))));
}

#[test]
fn englische_belege() {
    use ppc_docgen::modell::Sprache;
    for (de, en) in beispiel::alle().iter().zip(beispiel::alle_englisch()) {
        // German models stay as they were: no new field, same hash.
        assert!(!serde_json::to_string(de).unwrap().contains("sprache"));
        let modell = serde_json::to_string(&en).unwrap();
        assert!(modell.contains("\"sprache\":\"en\""), "{modell}");
        assert_eq!(
            serde_json::from_str::<Beleg>(&modell).unwrap().sprache,
            Sprache::En
        );
        let (a, b) = (erzeugen(de).unwrap(), erzeugen(&en).unwrap());
        assert_eq!(a.summen, b.summen, "{}", en.nummer);
        for x in &b.xml {
            let x = String::from_utf8_lossy(&x.inhalt);
            for wort in ["Zahlbar bis", "Bei Zahlung", "Steuerfreie", "Rechnung"] {
                assert!(!x.contains(wort), "{}: {wort}", en.nummer);
            }
        }
    }
}
