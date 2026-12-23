// Co-author: OpenAI Codex
//! Sample data for tests, previews and tests in CI (`examples/beispiele.rs`,
//! `ci/belege-pruefen.sh`). Seller with the company data of PPC, but **Example IBAN**; Buyer
//! invented.

use jiff::civil::{Date, date};

use crate::modell::*;

pub fn verkaeufer() -> Verkaeufer {
    Verkaeufer {
        partei: Partei {
            name: "Ing. Wolfgang Preier".into(),
            zusatz: "Penguin Power Communication".into(),
            strasse: "Sportplatzgasse 3".into(),
            plz: "7441".into(),
            ort: "Pilgersdorf".into(),
            land: "AT".into(),
            uid: Some("ATU44653709".into()),
            email: Some("rechnung@ppcshop.at".into()),
            kennung: None,
            peppol: Some("9915:ATU44653709".into()),
        },
        // Example IBAN from the bank's documents, not the company account.
        iban: "AT61 1904 3002 3457 3201".into(),
        bic: "BKAUATWW".into(),
        bank: String::new(),
        telefon: String::new(),
        web: "ppcshop.at".into(),
        fuss: vec![
            "Einzelunternehmen".into(),
            "Gewerbebehörde BH Oberpullendorf".into(),
            "Mitglied der WK Burgenland".into(),
        ],
    }
}

pub fn firma() -> Partei {
    Partei {
        name: "Muster Elektronik GmbH".into(),
        zusatz: "z. H. Einkauf".into(),
        strasse: "Hauptplatz 1".into(),
        plz: "7400".into(),
        ort: "Oberwart".into(),
        land: "AT".into(),
        uid: Some("ATU12345678".into()),
        email: Some("einkauf@muster-elektronik.example".into()),
        kennung: Some("K-100042".into()),
        peppol: Some("9915:ATU12345678".into()),
    }
}

pub fn privat() -> Partei {
    Partei {
        name: "Maria Musterfrau".into(),
        zusatz: String::new(),
        strasse: "Kirchengasse 5/2".into(),
        plz: "1070".into(),
        ort: "Wien".into(),
        land: "AT".into(),
        uid: None,
        email: Some("maria@example.org".into()),
        kennung: Some("K-100043".into()),
        peppol: None,
    }
}

pub fn firma_de() -> Partei {
    Partei {
        name: "Beispiel Technik GmbH".into(),
        zusatz: String::new(),
        strasse: "Marktstraße 10".into(),
        plz: "80331".into(),
        ort: "München".into(),
        land: "DE".into(),
        uid: Some("DE123456789".into()),
        email: Some("buchhaltung@beispiel-technik.example".into()),
        kennung: Some("K-100044".into()),
        peppol: Some("9930:DE123456789".into()),
    }
}

fn pos(nr: u32, art: &str, text: &str, menge: i64, preis: i64) -> Position {
    Position {
        nr,
        artikelnummer: art.into(),
        bezeichnung: text.into(),
        menge,
        einheit: "H87".into(),
        einzelpreis: preis,
        rabatt: 0,
        rabatt_grund: String::new(),
        steuer: Steuer::NORMAL_AT,
        seriennummern: Vec::new(),
        zeitraum: None,
    }
}

pub fn tag() -> Date {
    date(2027, 1, 15)
}

/// Invoice to a company in Austria with discount, serial number, subscription period and discount.
pub fn rechnung() -> Beleg {
    let mut b = Beleg::neu(Art::Rechnung, tag(), verkaeufer(), firma());
    b.leistungsdatum = Some(date(2027, 1, 14));
    b.kunden_referenz = Some("Bestellung 4711".into());
    b.lieferadresse = Some(Partei {
        name: "Muster Elektronik GmbH, Lager".into(),
        strasse: "Industriestraße 7".into(),
        plz: "7400".into(),
        ort: "Oberwart".into(),
        land: "AT".into(),
        ..Partei::default()
    });
    let mut p1 = pos(
        1,
        "PPC-NUC-14",
        "Mini-PC NUC 14 Pro, i5, 16 GB, 512 GB SSD",
        2000,
        64_900,
    );
    p1.seriennummern = vec!["G6NUC14A0001".into(), "G6NUC14A0002".into()];
    p1.rabatt = 2_596;
    p1.rabatt_grund = "Rabatt 2 %".into();
    let p2 = pos(2, "PPC-KAB-HDMI2", "HDMI-Kabel 2 m, 8K", 3000, 1_290);
    let mut p3 = pos(
        3,
        "PPC-HOST-S",
        "Hosting S (Colocation), Jänner 2027",
        1000,
        4_900,
    );
    p3.einheit = "MON".into();
    p3.zeitraum = Some(Zeitraum {
        von: date(2027, 1, 1),
        bis: date(2027, 1, 31),
    });
    b.positionen = vec![p1, p2, p3];
    b.zahlung = Some(Zahlung {
        faellig: date(2027, 2, 14),
        skonto: Some(Skonto {
            bis: date(2027, 1, 25),
            prozent: 200,
        }),
        zahlart: Zahlart::Ueberweisung,
        mandat: None,
        kunden_iban: None,
        glaeubiger_id: None,
        bezahlt: 0,
    });
    b.hinweise = vec![
        "Gewährleistung nach den gesetzlichen Bestimmungen. Es gelten unsere AGB (ppcshop.at/agb)."
            .into(),
    ];
    b
}

/// Invoice to a private person, paid with a card.
pub fn rechnung_privat() -> Beleg {
    let mut b = Beleg::neu(Art::Rechnung, tag(), verkaeufer(), privat());
    b.leistungsdatum = Some(tag());
    b.positionen = vec![pos(1, "PPC-MAUS-1", "Funkmaus, leise", 1000, 2_490)];
    b.zahlung = Some(Zahlung {
        faellig: tag(),
        skonto: None,
        zahlart: Zahlart::Karte,
        mandat: None,
        kunden_iban: None,
        glaeubiger_id: None,
        bezahlt: 2_988,
    });
    b
}

/// Intra-Community delivery to Germany with SEPA direct debit.
pub fn rechnung_ig() -> Beleg {
    let mut b = Beleg::neu(Art::Rechnung, tag(), verkaeufer(), firma_de());
    b.leistungsdatum = Some(date(2027, 1, 13));
    b.kunden_referenz = Some("PO-2027-0099".into());
    let mut p = pos(1, "PPC-SW-24", "Switch 24 Port, verwaltet", 1000, 35_000);
    p.steuer = Steuer {
        kategorie: Kategorie::K,
        satz: 0,
    };
    b.positionen = vec![p];
    b.zahlung = Some(Zahlung {
        faellig: date(2027, 1, 29),
        skonto: None,
        zahlart: Zahlart::Lastschrift,
        mandat: Some("PPC-M-000017".into()),
        kunden_iban: Some("DE02 1203 0000 0000 2020 51".into()),
        glaeubiger_id: Some("AT12ZZZ00000000001".into()),
        bezahlt: 0,
    });
    b
}

/// Credit to the account (return of a position).
pub fn gutschrift(bezug: &str) -> Beleg {
    let mut b = Beleg::neu(Art::Gutschrift, date(2027, 1, 20), verkaeufer(), firma());
    b.leistungsdatum = Some(date(2027, 1, 19));
    b.kunden_referenz = Some("Bestellung 4711".into());
    b.bezug = vec![Bezug {
        nummer: bezug.into(),
        datum: tag(),
    }];
    b.positionen = vec![pos(
        1,
        "PPC-KAB-HDMI2",
        "Rückgabe HDMI-Kabel 2 m, 8K",
        1000,
        1_290,
    )];
    b.zahlung = Some(Zahlung {
        faellig: date(2027, 1, 27),
        skonto: None,
        zahlart: Zahlart::Ueberweisung,
        mandat: None,
        kunden_iban: None,
        glaeubiger_id: None,
        bezahlt: 0,
    });
    b
}

pub fn lieferschein(auftrag: &str) -> Beleg {
    let mut b = Beleg::neu(Art::Lieferschein, date(2027, 1, 14), verkaeufer(), firma());
    b.leistungsdatum = Some(date(2027, 1, 14));
    b.kunden_referenz = Some("Bestellung 4711".into());
    b.bezug = vec![Bezug {
        nummer: auftrag.into(),
        datum: date(2027, 1, 12),
    }];
    let mut p1 = pos(
        1,
        "PPC-NUC-14",
        "Mini-PC NUC 14 Pro, i5, 16 GB, 512 GB SSD",
        2000,
        0,
    );
    p1.seriennummern = vec!["G6NUC14A0001".into(), "G6NUC14A0002".into()];
    b.positionen = vec![p1, pos(2, "PPC-KAB-HDMI2", "HDMI-Kabel 2 m, 8K", 3000, 0)];
    b
}

pub fn auftragsbestaetigung() -> Beleg {
    let mut b = Beleg::neu(
        Art::Auftragsbestaetigung,
        date(2027, 1, 12),
        verkaeufer(),
        firma(),
    );
    b.kunden_referenz = Some("Bestellung 4711".into());
    b.leistungsdatum = Some(date(2027, 1, 14));
    b.positionen = rechnung().positionen;
    for p in &mut b.positionen {
        if p.rabatt != 0 {
            p.rabatt_grund = "Rabatt".into();
        }
    }
    b.hinweise = vec!["Voraussichtliche Lieferung am 14.01.2027.".into()];
    b
}

pub fn angebot() -> Beleg {
    let mut b = Beleg::neu(Art::Angebot, date(2027, 1, 5), verkaeufer(), firma());
    b.gueltig_bis = Some(date(2027, 2, 5));
    b.positionen = vec![
        pos(
            1,
            "PPC-NUC-14",
            "Mini-PC NUC 14 Pro, i5, 16 GB, 512 GB SSD",
            10_000,
            64_900,
        ),
        pos(2, "PPC-EINR", "Einrichtung je Gerät", 10_000, 4_500),
    ];
    b.positionen[1].einheit = "HUR".into();
    b
}

pub fn mahnung(rechnung: &str) -> Beleg {
    let mut b = Beleg::neu(Art::Mahnung, date(2027, 3, 1), verkaeufer(), firma());
    b.mahnung = Some(Mahnung {
        stufe: 1,
        posten: vec![OffenerPosten {
            nummer: rechnung.into(),
            datum: tag(),
            faellig: date(2027, 2, 14),
            offen: 151_012,
        }],
        spesen: 0,
        zinsen: 0,
    });
    b.zahlung = Some(Zahlung {
        faellig: date(2027, 3, 15),
        skonto: None,
        zahlart: Zahlart::Ueberweisung,
        mandat: None,
        kunden_iban: None,
        glaeubiger_id: None,
        bezahlt: 0,
    });
    b
}

/// All examples with fixed numbers (without database).
pub fn alle() -> Vec<Beleg> {
    let mut v = vec![
        rechnung(),
        rechnung_privat(),
        rechnung_ig(),
        gutschrift("RE-2027-000001"),
        lieferschein("AU-2027-000001"),
        auftragsbestaetigung(),
        angebot(),
        mahnung("RE-2027-000001"),
    ];
    let mut zaehler = std::collections::HashMap::new();
    for b in &mut v {
        let n = zaehler.entry(b.art.kreis()).or_insert(0u32);
        *n += 1;
        b.nummer = format!("{}-{}-{:06}", b.art.kreis(), b.datum.year(), n);
    }
    v
}

/// The same documents in English, with their own numbers.
pub fn alle_englisch() -> Vec<Beleg> {
    alle()
        .into_iter()
        .map(|mut b| {
            b.sprache = Sprache::En;
            b.nummer = b.nummer.replacen("-0000", "-0001", 1);
            if b.art == Art::Auftragsbestaetigung {
                b.hinweise = vec!["Expected delivery on 14 January 2027.".into()];
            }
            b
        })
        .collect()
}
