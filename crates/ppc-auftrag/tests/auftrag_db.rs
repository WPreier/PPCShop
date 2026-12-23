//! Database tests for orders on invoice (migrations 0023 and 0025; chapters 42, 47 A-05 to A-08, 53).
//! Scenarios (without mails and web pages, which come with later modules): ZAH-14, ZAH-15, ZAH-24,
//! KON-06, KON-11, KON-12, VK-01, VK-07 to VK-10, VK-14, VK-22, VK-23, VK-24, VK-26, RF-01, RF-05,
//! RF-06, RF-10, RF-11, RF-12, RF-18, RF-21, PH-02, DSG-01, DSG-07.
//!
//! Need `PPC_TEST_DATABASE_URL` (superuser), otherwise skipped; mandatory with `PPC_DB_PFLICHT=1`.

#![allow(clippy::unwrap_used)]

use jiff::{SignedDuration, Timestamp};
use postgres::{Client, NoTls, Transaction};
use ppc_aufgabe::{self as aufgabe, Prioritaet, Typ};
use ppc_auftrag::kasse::{Anfrage, Besteller, Kassenstand, kassenstand};
use ppc_auftrag::{self as auftrag, Ausgang, Status};
use ppc_cradipa::antworten::{Ampel, Entscheidung};
use ppc_db::migration;
use ppc_db::protokoll::Bestaetigung;
use ppc_katalog::artikel::{Artikel, Gruppe, Hersteller};
use ppc_katalog::db::{self, Admin, Ergebnis, Zeit};
use ppc_katalog::feed::Format;
use ppc_katalog::nachweis::{self, Lage};
use ppc_kunde::vorgabe;
use ppc_kunde::{
    self as kunde, Adressart, Adresse, Akteur, Geltung, Kondition, Kundenart, Loeschung,
    NeuerKunde, Regel, Rolle, Sperrgrund, Vereinbarung, Weg,
};
use ppc_lager::Lagerregel;
use ppc_lager::db::{self as lager, Eingang};
use ppc_preis::kalkulation::Rundung;
use ppc_preis::schutz::Schwellen;
use ppc_preis::{Betrag, Bp, Cent, UST_AT};
use uuid::Uuid;

struct TestDb {
    admin_url: String,
    name: String,
    client: Client,
}

impl TestDb {
    fn neu() -> Option<Self> {
        let Ok(url) = std::env::var("PPC_TEST_DATABASE_URL") else {
            assert!(
                std::env::var("PPC_DB_PFLICHT").is_err(),
                "PPC_DB_PFLICHT gesetzt, aber PPC_TEST_DATABASE_URL fehlt"
            );
            eprintln!("übersprungen: PPC_TEST_DATABASE_URL nicht gesetzt");
            return None;
        };
        let name = format!("ppc_test_{}", Uuid::new_v4().simple());
        let mut admin = Client::connect(&url, NoTls).expect("Verbindung zur Test-Datenbank");
        admin
            .batch_execute(&format!("CREATE DATABASE {name}"))
            .unwrap();
        let mut cfg: postgres::Config = url.parse().unwrap();
        cfg.dbname(&name);
        let mut client = cfg.connect(NoTls).unwrap();
        migration::migrieren(&mut client).expect("Migration");
        Some(Self {
            admin_url: url,
            name,
            client,
        })
    }

    /// Transaction with Roll.
    fn als<T>(&mut self, rolle: &str, f: impl FnOnce(&mut Transaction<'_>) -> T) -> T {
        let mut tx = self.client.transaction().unwrap();
        tx.batch_execute(&format!("SET LOCAL ROLE {rolle}"))
            .unwrap();
        let r = f(&mut tx);
        tx.commit().unwrap();
        r
    }
}

impl Drop for TestDb {
    fn drop(&mut self) {
        if let Ok(mut admin) = Client::connect(&self.admin_url, NoTls) {
            let _ = admin.batch_execute(&format!(
                "DROP DATABASE IF EXISTS {} WITH (FORCE)",
                self.name
            ));
        }
    }
}

macro_rules! db {
    () => {
        match TestDb::neu() {
            Some(d) => d,
            None => return,
        }
    };
}

/// A Monday.
fn start() -> Timestamp {
    "2027-02-01T08:00:00Z".parse().unwrap()
}

fn zeit(stunden: i64) -> Zeit {
    let jetzt = start() + SignedDuration::from_hours(stunden);
    Zeit {
        jetzt,
        datum: jetzt.to_zoned_datetime(jiff::tz::TimeZone::UTC).date(),
    }
}

fn admin(name: &str) -> Admin {
    Admin {
        name: name.into(),
        bestaetigung: Bestaetigung::Keine,
        it_ticket_id: None,
    }
}

fn stufe3() -> Admin {
    Admin {
        bestaetigung: Bestaetigung::Passkey,
        ..admin("wolfgang")
    }
}

/// Two items for sale: A-000001 costs 115.00 net (138.00 gross), A-000002 1,150.00 net
/// (1,380.00 gross). The supplier has 5 of each, own stock is empty.
fn sortiment(d: &mut TestDb) {
    let z = zeit(0);
    d.als("ppc_core", |tx| {
        db::hersteller_anlegen(
            tx,
            &Hersteller {
                id: "lenovo".into(),
                name: "Lenovo PC HK Limited".into(),
                marke: Some("Lenovo".into()),
                land: "HK".into(),
                postanschrift: None,
                email: None,
                eu_verantwortlich: None,
            },
        )
        .unwrap();
        db::gruppe_anlegen(
            tx,
            &Gruppe {
                id: "notebooks".into(),
                name: "Notebooks".into(),
                aufschlag: Bp(1500),
                rabatt: Bp(0),
                mindestaufschlag: Bp(800),
                ust: UST_AT,
                rundung: Rundung::Cent,
            },
        )
        .unwrap();
        let format: Format = serde_json::from_value(serde_json::json!({
            "spalten": {"haendlernummer": "Nr", "ek_netto": "EK", "bestand": "Lager",
                        "gtin": "EAN", "bezeichnung": "Name", "lieferzeit_tage": "Tage"}
        }))
        .unwrap();
        // Valid for 30 days, so that the later deadlines do not fail because of old lists.
        db::lieferant_anlegen(tx, "api", "API", 100, 720, Betrag(0), &format).unwrap();
        lager::lagerort_anlegen(tx, "pilgersdorf", "R1-01", "Regal 1").unwrap();
        for (nr, ean, mpn) in ARTIKEL {
            db::artikel_anlegen(
                tx,
                &Artikel {
                    artikelnummer: nr.into(),
                    gtin: Some(ean.into()),
                    hersteller_id: "lenovo".into(),
                    mpn: Some(mpn.into()),
                    name: format!("Testartikel {nr}"),
                    beschreibung: String::new(),
                    gruppe_id: "notebooks".into(),
                    aufschlag: None,
                    produktrabatt: Bp(0),
                    mindestaufschlag: None,
                    zoll: Betrag(0),
                    paketabgabe: Betrag(0),
                },
                "w",
                &z,
            )
            .unwrap();
            lager::lagerregel_setzen(
                tx,
                nr,
                "pilgersdorf",
                &Lagerregel::ExternGenuegt,
                &admin("wolfgang"),
                &z,
            )
            .unwrap();
            db::versandmasse_setzen(tx, nr, &MASSE, "w", &z).unwrap();
            db::status_setzen(tx, nr, "aktiv", "w", &z).unwrap();
            pruefen(tx, nr, Ampel::Green, 30, &z);
        }
    });
    preisliste(d, "100,00", 5, &z);
    d.als("ppc_core", |tx| {
        db::zuordnungen_vorschlagen(tx, "api").unwrap();
        for (nr, _, mpn) in ARTIKEL {
            db::zuordnung_bestaetigen(tx, "api", mpn, nr, "w", &z).unwrap();
            let Ergebnis::Vorgeschlagen { id, .. } =
                db::preis_berechnen(tx, nr, &Schwellen::default(), &z).unwrap()
            else {
                panic!()
            };
            db::vorschlag_freigeben(tx, id, &stufe3(), &z).unwrap();
        }
    });
}

/// 2 kg, 40 × 25 × 10 cm = 0.01 m³.
const MASSE: db::Versandmasse = db::Versandmasse {
    gewicht_g: 2_000,
    laenge_mm: 400,
    breite_mm: 250,
    hoehe_mm: 100,
};

/// Evidence for Austria, valid for `tage` days.
fn pruefen(tx: &mut Transaction<'_>, nr: &str, ampel: Ampel, tage: i64, z: &Zeit) {
    nachweis::ablegen(
        tx,
        nr,
        "AT",
        &"ab".repeat(32),
        &Entscheidung {
            engine_id: "cradipa-test".into(),
            policy_pack_version: "eu-core-2027.01".into(),
            overall: ampel,
            findings: vec![],
        },
        z.jetzt + SignedDuration::from_hours(24 * tage),
        z,
    )
    .unwrap();
}

const ARTIKEL: [(&str, &str, &str); 2] = [
    ("A-000001", "4043619838691", "D-1"),
    ("A-000002", "4006381333931", "D-2"),
];

fn preisliste(d: &mut TestDb, ek_1: &str, bestand: i32, z: &Zeit) {
    let s = format!(
        "Nr;EAN;Name;EK;Lager;Tage\nD-1;{};Klein;{ek_1};{bestand};2\nD-2;{};Groß;1000,00;{bestand};2\n",
        ARTIKEL[0].1, ARTIKEL[1].1
    );
    d.als("ppc_feed", |tx| {
        db::preisliste_einlesen(tx, "api", s.as_bytes(), z).unwrap();
    });
}

fn eigener_bestand(d: &mut TestDb, nr: &str, menge: i32) {
    d.als("ppc_core", |tx| {
        lager::wareneingang(
            tx,
            &Eingang {
                artikelnummer: nr.into(),
                lager: "pilgersdorf".into(),
                lagerort: "R1-01".into(),
                menge,
                bestellung: None,
                kontrolleur: "wolfgang".into(),
                anmerkung: String::new(),
            },
            &zeit(0),
        )
        .unwrap();
    });
}

struct Kunde {
    nr: String,
    inhaber: Uuid,
    /// Order placer without approval right.
    besteller: Uuid,
    rechnung: Uuid,
    lieferung: Uuid,
}

/// Confirmed company with invoice purchase and the order limit of € 1,000.
fn kunde_neu(d: &mut TestDb) -> Kunde {
    kunde_mit(d, Kundenart::Firma, Regel::default())
}

fn kunde_mit(d: &mut TestDb, art: Kundenart, regel: Regel) -> Kunde {
    let z = zeit(0);
    let adresse = |art| Adresse {
        art,
        name: "Musterbetrieb Geheim".into(),
        zusatz: String::new(),
        strasse: "Teststraße 1".into(),
        plz: "1010".into(),
        ort: "Wien".into(),
        land: "AT".into(),
    };
    d.als("ppc_core", |tx| {
        let k = kunde::anlegen(
            tx,
            &NeuerKunde {
                art,
                direktkunde: true,
                name: "Musterbetrieb Geheim".into(),
                uid: None,
                inhaber_name: "Ina Inhaberin".into(),
                inhaber_email: "ina@example.test".into(),
                rechnungsadresse: adresse(Adressart::Rechnung),
            },
            &admin("wolfgang"),
            &z,
        )
        .unwrap();
        let nr = k.kundennummer;
        let wer = Akteur::Benutzer(k.inhaber);
        kunde::bestaetigen(tx, &nr, Weg::Admin, &admin("wolfgang"), &z).unwrap();
        let regel = Regel {
            rechnungskauf: true,
            ..regel
        };
        kunde::regel_setzen(tx, &nr, &regel, "Direktkunde", &stufe3(), &z).unwrap();
        let besteller = if art == Kundenart::Firma {
            kunde::benutzer_anlegen(
                tx,
                &nr,
                "Bert Besteller",
                "bert@example.test",
                Rolle::Besteller,
                None,
                &wer,
                &z,
            )
            .unwrap()
        } else {
            k.inhaber
        };
        let lieferung =
            kunde::adresse_anlegen(tx, &nr, &adresse(Adressart::Lieferung), &wer).unwrap();
        Kunde {
            nr,
            inhaber: k.inhaber,
            besteller,
            rechnung: k.rechnungsadresse,
            lieferung,
        }
    })
}

impl Kunde {
    fn anfrage(&self, positionen: &[(&str, u32)]) -> Anfrage<'static> {
        Anfrage {
            kundennummer: self.nr.clone(),
            besteller: Besteller::Benutzer(self.besteller),
            positionen: positionen.iter().map(|(n, m)| ((*n).into(), *m)).collect(),
            rechnungsadresse: self.rechnung,
            lieferadresse: self.lieferung,
            bestellreferenz: "Ref Geheim".into(),
            kostenstelle: String::new(),
        }
    }
}

const ALLES: [&str; 4] = ["agb", "ruecktritt", "ara", "e_zustellung"];

fn stand(d: &mut TestDb, a: &Anfrage<'_>, z: &Zeit) -> Kassenstand {
    d.als("ppc_core", |tx| kassenstand(tx, a, z).unwrap())
}

fn pruefungen(k: &Kassenstand) -> Vec<&'static str> {
    k.befunde.iter().map(|b| b.pruefung).collect()
}

/// Checkout and order button in a row.
fn bestellen(d: &mut TestDb, a: &Anfrage<'_>, z: &Zeit) -> (String, Status) {
    let ks = stand(d, a, z);
    assert!(ks.bestellbar(), "{:?}", ks.befunde);
    match d.als("ppc_core", |tx| {
        auftrag::bestellen(tx, a, &ks.pruefsumme, Uuid::new_v4(), &ALLES, z).unwrap()
    }) {
        Ausgang::Bestellt {
            nummer,
            status,
            neu: true,
        } => (nummer, status),
        x => panic!("{x:?}"),
    }
}

/// Runs something that has to fail and rolls it back.
fn fehler<T: std::fmt::Debug>(
    d: &mut TestDb,
    f: impl FnOnce(&mut Transaction<'_>) -> Result<T, String>,
) -> String {
    let mut tx = d.client.transaction().unwrap();
    tx.batch_execute("SET LOCAL ROLE ppc_core").unwrap();
    f(&mut tx).unwrap_err()
}

fn status(d: &mut TestDb, nummer: &str) -> Status {
    d.als("ppc_core", |tx| auftrag::lesen(tx, nummer).unwrap().status)
}

/// Events of an order without those of the open points.
fn ereignisse(d: &mut TestDb, nummer: &str) -> Vec<String> {
    d.client
        .query(
            "SELECT event_type FROM journal.ereignis
              WHERE geschaefts_ref = $1 AND event_type NOT LIKE 'AUFGABE%' ORDER BY seq",
            &[&auftrag::bezug(nummer)],
        )
        .unwrap()
        .iter()
        .map(|r| r.get(0))
        .collect()
}

fn anzahl(d: &mut TestDb, sql: &str) -> i64 {
    d.client
        .query_one(&format!("SELECT count(*) FROM {sql}"), &[])
        .unwrap()
        .get(0)
}

/// Reserved pieces of an order: (with expiry, fixed).
fn reserviert(d: &mut TestDb, nummer: &str) -> (i64, i64) {
    let r = d
        .client
        .query_one(
            "SELECT coalesce(sum(menge) FILTER (WHERE art = 'reservierung'), 0)::bigint,
                    coalesce(sum(menge) FILTER (WHERE art = 'zuordnung'), 0)::bigint
               FROM lager.reservierung WHERE bezug = $1 AND status = 'aktiv'",
            &[&auftrag::bezug(nummer)],
        )
        .unwrap();
    (r.get(0), r.get(1))
}

fn punkt(d: &mut TestDb, typ: Typ, nummer: &str) -> Option<aufgabe::Punkt> {
    d.als("ppc_core", |tx| {
        aufgabe::offener(tx, typ, &auftrag::bezug(nummer)).unwrap()
    })
}

/// DSG-07: neither names nor addresses in the journal, in the open points or in the order itself.
fn ohne_personen(d: &mut TestDb) {
    for sql in [
        "SELECT convert_from(payload_kanon, 'UTF8') || actor FROM journal.ereignis",
        "SELECT satz || daten::text FROM aufgabe.punkt",
        "SELECT to_jsonb(b)::text FROM auftrag.bestellung b",
    ] {
        for r in d.client.query(sql, &[]).unwrap() {
            let text: String = r.get(0);
            for wort in ["Geheim", "Ina ", "Bert", "Teststraße", "example.test"] {
                assert!(!text.contains(wort), "{wort} in {text}");
            }
        }
    }
}

/// ZAH-14, ZAH-24: below the limit accepted at once; with the open order above € 1,000 PPC decides.
#[test]
fn zah_14_zah_24_bestellgrenze_kumuliert() {
    let mut d = db!();
    sortiment(&mut d);
    eigener_bestand(&mut d, "A-000001", 3);
    let k = kunde_neu(&mut d);
    let z = zeit(1);

    // 5 pieces: 3 own, 2 from the supplier. 690.00 gross.
    let a = k.anfrage(&[("A-000001", 5)]);
    let ks = stand(&mut d, &a, &z);
    assert_eq!(
        (ks.netto, ks.steuer, ks.brutto),
        (Cent(57_500), Cent(11_500), Cent(69_000))
    );
    assert_eq!(ks.noetige_bestaetigungen(), ["agb"]);
    let (erste, s) = bestellen(&mut d, &a, &z);
    assert_eq!((erste.as_str(), s), ("BE-2027-000001", Status::Angenommen));
    assert_eq!(reserviert(&mut d, &erste), (0, 3));
    let r = d
        .client
        .query_one(
            "SELECT eigen, zu_beschaffen, einzel_netto_cent FROM auftrag.position",
            &[],
        )
        .unwrap();
    assert_eq!(
        (r.get::<_, i32>(0), r.get::<_, i32>(1), r.get::<_, i64>(2)),
        (3, 2, 11_500)
    );
    assert_eq!(
        ereignisse(&mut d, &erste),
        ["BESTELLUNG_EINGEGANGEN", "AUFTRAG_ANGENOMMEN"]
    );

    // 690.00 + 276.00 = 966.00: still below. + 138.00 = 1,104.00: above.
    let (_, s) = bestellen(&mut d, &k.anfrage(&[("A-000001", 2)]), &z);
    assert_eq!(s, Status::Angenommen);
    let a = k.anfrage(&[("A-000001", 1)]);
    assert_eq!(pruefungen(&stand(&mut d, &a, &z)), ["K-19"]);
    let (nr, s) = bestellen(&mut d, &a, &z);
    assert_eq!(s, Status::WartetPpc);
    let p = punkt(&mut d, Typ::BestellungFreigabe, &nr).unwrap();
    assert_eq!((p.admin_stufe, p.prioritaet), (2, Prioritaet::Normal));
    assert_eq!(p.daten["kundennummer"], k.nr);
    // Two working days: Wednesday.
    assert_eq!(p.frist, Some("2027-02-03T09:00:00Z".parse().unwrap()));

    let s = d.als("ppc_core", |tx| {
        auftrag::ppc_freigabe(tx, &nr, &admin("wolfgang"), true, "Guter Kunde", &z).unwrap()
    });
    assert_eq!(s, Status::Angenommen);
    assert!(punkt(&mut d, Typ::BestellungFreigabe, &nr).is_none());
    assert_eq!(
        ereignisse(&mut d, &nr),
        [
            "BESTELLUNG_EINGEGANGEN",
            "BESTELLFREIGABE_ANGEFORDERT",
            "ADMIN_AKTION",
            "BESTELLFREIGABE_ERTEILT",
            "AUFTRAG_ANGENOMMEN"
        ]
    );
    // Decided once.
    fehler(&mut d, |tx| {
        auftrag::ppc_freigabe(tx, &nr, &admin("wolfgang"), true, "Nochmal", &z)
    });

    // Another customer has his own limit.
    let k2 = kunde_neu(&mut d);
    assert!(pruefungen(&stand(&mut d, &k2.anfrage(&[("A-000001", 5)]), &z)).is_empty());
    ohne_personen(&mut d);
}

/// ZAH-15: rejection ends the order and releases the stock. RF-21: immediate acceptance.
#[test]
fn zah_15_ablehnung_und_rf_21_sofortannahme() {
    let mut d = db!();
    sortiment(&mut d);
    eigener_bestand(&mut d, "A-000002", 1);
    let k = kunde_neu(&mut d);
    let z = zeit(1);
    let (nr, s) = bestellen(&mut d, &k.anfrage(&[("A-000002", 1)]), &z);
    assert_eq!(s, Status::WartetPpc);
    assert_eq!(reserviert(&mut d, &nr), (1, 0));
    let s = d.als("ppc_core", |tx| {
        auftrag::ppc_freigabe(tx, &nr, &admin("wolfgang"), false, "Bonität", &z).unwrap()
    });
    assert_eq!(s, Status::Erloschen);
    assert_eq!(reserviert(&mut d, &nr), (0, 0));
    assert_eq!(
        ereignisse(&mut d, &nr)[3..],
        ["BESTELLFREIGABE_ABGELEHNT", "BESTELLUNG_ERLOSCHEN"]
    );
    assert!(punkt(&mut d, Typ::BestellungFreigabe, &nr).is_none());
    // The rejected amount no longer counts.
    assert!(pruefungen(&stand(&mut d, &k.anfrage(&[("A-000001", 5)]), &z)).is_empty());

    let sofort = Regel {
        sofortannahme: true,
        ..Regel::default()
    };
    let k = kunde_mit(&mut d, Kundenart::Privat, sofort);
    let a = k.anfrage(&[("A-000002", 1)]);
    let ks = stand(&mut d, &a, &z);
    assert!(ks.befunde.is_empty());
    // K-20: without the confirmations nothing happens.
    let ohne = d.als("ppc_core", |tx| {
        auftrag::bestellen(tx, &a, &ks.pruefsumme, Uuid::new_v4(), &["agb"], &z).unwrap()
    });
    let Ausgang::BestaetigungFehlt(f) = ohne else {
        panic!("{ohne:?}")
    };
    assert_eq!(f, ["ruecktritt", "ara", "e_zustellung"]);
    let (nr, s) = bestellen(&mut d, &a, &z);
    assert_eq!(s, Status::Angenommen);
    assert_eq!(reserviert(&mut d, &nr), (0, 1));
}

/// KON-12, RF-18: a locked customer cannot order, and his waiting order cannot be approved.
#[test]
fn kon_12_rf_18_sperre() {
    let mut d = db!();
    sortiment(&mut d);
    let k = kunde_neu(&mut d);
    let z = zeit(1);
    let (nr, _) = bestellen(&mut d, &k.anfrage(&[("A-000002", 1)]), &z);
    let a = k.anfrage(&[("A-000001", 1)]);
    let vorher = stand(&mut d, &a, &z);
    d.als("ppc_core", |tx| {
        kunde::sperren(tx, &k.nr, Sperrgrund::Zahlungsverzug, None, &z).unwrap();
    });
    assert!(!stand(&mut d, &a, &z).bestellbar());
    // The checkout was open before the lock.
    let r = d.als("ppc_core", |tx| {
        auftrag::bestellen(tx, &a, &vorher.pruefsumme, Uuid::new_v4(), &ALLES, &z).unwrap()
    });
    let Ausgang::Geaendert(ks) = r else {
        panic!("{r:?}")
    };
    assert!(pruefungen(&ks).contains(&"K-01"));
    let e = fehler(&mut d, |tx| {
        auftrag::ppc_freigabe(tx, &nr, &admin("wolfgang"), true, "Test", &z)
    });
    assert_eq!(e, "Das Konto ist gesperrt, zuerst die Sperre klären");
    d.als("ppc_core", |tx| {
        kunde::entsperren(tx, &k.nr, Some(&admin("wolfgang")), &z).unwrap();
        auftrag::ppc_freigabe(tx, &nr, &admin("wolfgang"), true, "Bezahlt", &z).unwrap();
    });
}

/// VK-01, PH-02, KON-06, KON-11: without confirmation or invoice purchase, with a reader, abroad, unavailable: no order.
#[test]
fn ph_02_vk_01_hindernisse() {
    let mut d = db!();
    sortiment(&mut d);
    let k = kunde_neu(&mut d);
    let fremd = kunde_neu(&mut d);
    let z = zeit(1);

    // Supplier has 5: 6 are not available (K-07), unknown item (K-02), quantity 0 (K-05).
    let ks = stand(
        &mut d,
        &k.anfrage(&[("A-000001", 6), ("A-999999", 1), ("A-000002", 0)]),
        &z,
    );
    assert_eq!(pruefungen(&ks), ["K-07", "K-05", "K-02"]);
    // KON-06: user and address of another customer do not exist.
    let mut a = k.anfrage(&[("A-000001", 1)]);
    a.besteller = Besteller::Benutzer(fremd.inhaber);
    let e = fehler(&mut d, |tx| kassenstand(tx, &a, &z).map(|_| ()));
    assert_eq!(e, "Benutzer unbekannt");
    let mut a = k.anfrage(&[("A-000001", 1)]);
    a.lieferadresse = fremd.lieferung;
    let e = fehler(&mut d, |tx| kassenstand(tx, &a, &z).map(|_| ()));
    assert_eq!(e, "Adresse unbekannt");

    let (leser, ausland) = d.als("ppc_core", |tx| {
        let wer = Akteur::Benutzer(k.inhaber);
        let l = kunde::benutzer_anlegen(
            tx,
            &k.nr,
            "Lea",
            "lea@example.test",
            Rolle::Leser,
            None,
            &wer,
            &z,
        )
        .unwrap();
        let mut adr = kunde::adresse(tx, &k.nr, k.lieferung).unwrap();
        adr.land = "DE".into();
        (l, kunde::adresse_anlegen(tx, &k.nr, &adr, &wer).unwrap())
    });
    let mut a = k.anfrage(&[("A-000001", 1)]);
    a.besteller = Besteller::Benutzer(leser);
    a.lieferadresse = ausland;
    // Evidence exists only for Austria.
    assert_eq!(pruefungen(&stand(&mut d, &a, &z)), ["K-01", "K-02", "K-16"]);

    d.als("ppc_core", |tx| {
        kunde::regel_setzen(tx, &k.nr, &Regel::default(), "Entzogen", &stufe3(), &z).unwrap();
    });
    let ks = stand(&mut d, &k.anfrage(&[("A-000001", 1)]), &z);
    assert_eq!(pruefungen(&ks), ["K-17"]);
    d.client
        .execute(
            "UPDATE kunde.konto SET bestaetigt_weg = NULL, bestaetigt_am = NULL",
            &[],
        )
        .unwrap();
    let ks = stand(&mut d, &k.anfrage(&[("A-000001", 1)]), &z);
    assert_eq!(pruefungen(&ks), ["K-01", "K-17"]);
    assert_eq!(anzahl(&mut d, "auftrag.bestellung"), 0);
}

/// VK-08, VK-22, VK-23, VK-24, RF-11: company budget first, then the PPC limit. Nobody approves his own order.
#[test]
fn vk_22_rf_11_firmenfreigabe_dann_ppc() {
    let mut d = db!();
    sortiment(&mut d);
    eigener_bestand(&mut d, "A-000002", 1);
    let k = kunde_neu(&mut d);
    let z = zeit(1);
    let inhaber = Akteur::Benutzer(k.inhaber);
    d.als("ppc_core", |tx| {
        kunde::budget_setzen(tx, &k.nr, Some(k.besteller), Some(Cent(20_000)), &inhaber).unwrap();
    });
    // 138.00 within the budget of 200.00, the second piece is not.
    let (_, s) = bestellen(&mut d, &k.anfrage(&[("A-000001", 1)]), &z);
    assert_eq!(s, Status::Angenommen);
    let (nr, s) = bestellen(&mut d, &k.anfrage(&[("A-000001", 1)]), &z);
    assert_eq!(s, Status::WartetFirma);
    // No open point for PPC: the company decides.
    assert!(punkt(&mut d, Typ::BestellungFreigabe, &nr).is_none());
    let e = fehler(&mut d, |tx| {
        auftrag::ppc_freigabe(tx, &nr, &admin("wolfgang"), true, "Test", &z)
    });
    assert!(e.contains("wartet nicht auf diese Freigabe"), "{e}");
    // VK-24: the person who ordered has no right, and even with it not for the own order.
    let selbst = Akteur::Benutzer(k.besteller);
    let e = fehler(&mut d, |tx| {
        auftrag::firmenfreigabe(tx, &nr, &selbst, true, "", &z)
    });
    assert_eq!(e, "keine Berechtigung");
    d.als("ppc_core", |tx| {
        kunde::freigaberecht_setzen(tx, &k.nr, k.besteller, true, &inhaber, &z).unwrap();
    });
    let e = fehler(&mut d, |tx| {
        auftrag::firmenfreigabe(tx, &nr, &selbst, true, "", &z)
    });
    assert_eq!(e, "Die eigene Bestellung gibt jemand anderer frei");
    // VK-22: a customer admin may approve without the approval right.
    let s = d.als("ppc_core", |tx| {
        let adm = kunde::benutzer_anlegen(
            tx,
            &k.nr,
            "Adam",
            "adam@example.test",
            Rolle::Admin,
            None,
            &inhaber,
            &z,
        )
        .unwrap();
        auftrag::firmenfreigabe(tx, &nr, &Akteur::Benutzer(adm), true, "", &z).unwrap()
    });
    assert_eq!(s, Status::Angenommen);
    let art: String = d
        .client
        .query_one("SELECT wer_art FROM auftrag.freigabe", &[])
        .unwrap()
        .get(0);
    assert_eq!(art, "kunden_admin");
    // VK-23: the second decision comes too late.
    fehler(&mut d, |tx| {
        auftrag::firmenfreigabe(tx, &nr, &inhaber, false, "", &z)
    });

    // RF-11: both limits. Only after the company does PPC get the open point.
    let a = k.anfrage(&[("A-000002", 1)]);
    assert_eq!(pruefungen(&stand(&mut d, &a, &z)), ["K-18", "K-19"]);
    let (nr, s) = bestellen(&mut d, &a, &z);
    assert_eq!(s, Status::WartetFirma);
    let spaeter = zeit(13 * 24);
    let s = d.als("ppc_core", |tx| {
        auftrag::firmenfreigabe(tx, &nr, &inhaber, true, "", &spaeter).unwrap()
    });
    assert_eq!(s, Status::WartetPpc);
    assert!(punkt(&mut d, Typ::BestellungFreigabe, &nr).is_some());
    // The reservation now lasts as long as the approval of PPC.
    let gleich: bool = d
        .client
        .query_one(
            "SELECT r.ablauf = b.erlischt_am FROM auftrag.bestellung b
               JOIN lager.reservierung r ON r.bezug = 'BESTELLUNG:' || b.nummer
              WHERE b.nummer = $1",
            &[&nr],
        )
        .unwrap()
        .get(0);
    assert!(gleich);
    ohne_personen(&mut d);
}

/// VK-26: PPC enters an order for the customer; somebody else at PPC approves for the company.
#[test]
fn vk_26_ppc_erfasst_und_gibt_frei() {
    let mut d = db!();
    sortiment(&mut d);
    let k = kunde_neu(&mut d);
    let z = zeit(1);
    d.als("ppc_core", |tx| {
        kunde::budget_setzen(tx, &k.nr, None, Some(Cent(0)), &Akteur::Benutzer(k.inhaber)).unwrap();
    });
    let w = admin("wolfgang");
    let mut a = k.anfrage(&[("A-000001", 1)]);
    a.besteller = Besteller::Ppc(&w);
    let (nr, s) = bestellen(&mut d, &a, &z);
    assert_eq!(s, Status::WartetFirma);
    assert_eq!(ereignisse(&mut d, &nr)[0], "ADMIN_AKTION");
    let e = fehler(&mut d, |tx| {
        auftrag::firmenfreigabe(tx, &nr, &Akteur::Ppc(&w), true, "Anruf", &z)
    });
    assert_eq!(e, "Die selbst erfasste Bestellung gibt jemand anderer frei");
    let s = d.als("ppc_core", |tx| {
        auftrag::firmenfreigabe(tx, &nr, &Akteur::Ppc(&admin("eva")), true, "Anruf", &z).unwrap()
    });
    assert_eq!(s, Status::Angenommen);
    let r = d
        .client
        .query_one("SELECT wer_art, wer FROM auftrag.freigabe", &[])
        .unwrap();
    assert_eq!((r.get(0), r.get(1)), ("ppc_admin", "eva"));
}

/// RF-01: a new price between checkout and button: no order. RF-06: pressed twice, one order.
#[test]
fn rf_01_preisaenderung_und_rf_06_doppelklick() {
    let mut d = db!();
    sortiment(&mut d);
    let k = kunde_neu(&mut d);
    let z = zeit(1);
    let a = k.anfrage(&[("A-000001", 1)]);
    let alt = stand(&mut d, &a, &z);
    preisliste(&mut d, "101,00", 5, &z);
    d.als("ppc_core", |tx| {
        let e = db::preis_berechnen(tx, "A-000001", &Schwellen::default(), &z).unwrap();
        assert!(matches!(e, Ergebnis::Veroeffentlicht { .. }), "{e:?}");
    });
    let schluessel = Uuid::new_v4();
    let r = d.als("ppc_core", |tx| {
        auftrag::bestellen(tx, &a, &alt.pruefsumme, schluessel, &ALLES, &z).unwrap()
    });
    let Ausgang::Geaendert(neu) = r else {
        panic!("{r:?}")
    };
    assert_eq!(neu.netto, Cent(11_615));
    assert_eq!(anzahl(&mut d, "auftrag.bestellung"), 0);

    // Confirmed again: the same key twice gives the same order.
    let mut nummern = Vec::new();
    for erwartet in [true, false] {
        let r = d.als("ppc_core", |tx| {
            auftrag::bestellen(tx, &a, &neu.pruefsumme, schluessel, &ALLES, &z).unwrap()
        });
        let Ausgang::Bestellt { nummer, neu, .. } = r else {
            panic!("{r:?}")
        };
        assert_eq!(neu, erwartet);
        nummern.push(nummer);
    }
    assert_eq!(nummern[0], nummern[1]);
    assert_eq!(anzahl(&mut d, "auftrag.bestellung"), 1);
    // The same key with another cart is an error, not another order.
    let b = k.anfrage(&[("A-000001", 2)]);
    let ks = stand(&mut d, &b, &z);
    let e = fehler(&mut d, |tx| {
        auftrag::bestellen(tx, &b, &ks.pruefsumme, schluessel, &ALLES, &z)
    });
    assert_eq!(e, "Dieser Warenkorb wurde schon anders bestellt");

    // O-93: a later price does not touch the order, and nobody can change its positions.
    let mut tx = d.client.transaction().unwrap();
    tx.batch_execute("SET LOCAL ROLE ppc_core").unwrap();
    assert!(
        tx.execute("UPDATE auftrag.position SET menge = 2", &[])
            .is_err()
    );
    drop(tx);
    for sql in [
        "UPDATE auftrag.position SET bezeichnung = 'x'",
        "DELETE FROM auftrag.bestellung",
    ] {
        assert!(d.client.execute(sql, &[]).is_err(), "{sql}");
    }
    let mut tx = d.client.transaction().unwrap();
    tx.batch_execute("SET LOCAL ROLE ppc_core").unwrap();
    assert!(
        tx.execute("UPDATE auftrag.bestellung SET brutto_cent = 1", &[])
            .is_err()
    );
}

/// G-04: two customers, one last piece, the same moment. One gets it, the other nothing.
#[test]
fn letztes_stueck_gleichzeitig() {
    let mut d = db!();
    sortiment(&mut d);
    preisliste(&mut d, "100,00", 0, &zeit(0));
    eigener_bestand(&mut d, "A-000001", 1);
    let z = zeit(1);
    let mut faelle = Vec::new();
    for _ in 0..2 {
        let k = kunde_neu(&mut d);
        let a = k.anfrage(&[("A-000001", 1)]);
        let ks = stand(&mut d, &a, &z);
        faelle.push((a, ks.pruefsumme));
    }
    let mut cfg: postgres::Config = d.admin_url.parse().unwrap();
    cfg.dbname(&d.name);
    let los = std::sync::Barrier::new(2);
    let ergebnisse: Vec<bool> = std::thread::scope(|s| {
        let laeufe: Vec<_> = faelle
            .iter()
            .map(|(a, summe)| {
                let (cfg, los, z) = (&cfg, &los, &z);
                s.spawn(move || {
                    let mut c = cfg.connect(NoTls).unwrap();
                    los.wait();
                    let mut tx = c.transaction().unwrap();
                    tx.batch_execute("SET LOCAL ROLE ppc_core").unwrap();
                    let r =
                        auftrag::bestellen(&mut tx, a, summe, Uuid::new_v4(), &ALLES, z).unwrap();
                    tx.commit().unwrap();
                    matches!(r, Ausgang::Bestellt { .. })
                })
            })
            .collect();
        laeufe.into_iter().map(|h| h.join().unwrap()).collect()
    });
    assert_eq!(ergebnisse.iter().filter(|x| **x).count(), 1);
    assert_eq!(anzahl(&mut d, "auftrag.bestellung"), 1);
    assert_eq!(anzahl(&mut d, "lager.reservierung"), 1);
}

/// RF-05, VK-10: two colleagues order at the same moment against the same company budget. One goes
/// through, the other sees a changed checkout and needs the approval of the company.
#[test]
fn rf_05_firmenbudget_gleichzeitig() {
    let mut d = db!();
    sortiment(&mut d);
    let k = kunde_neu(&mut d);
    let z = zeit(1);
    d.als("ppc_core", |tx| {
        let wer = Akteur::Benutzer(k.inhaber);
        kunde::budget_setzen(tx, &k.nr, None, Some(Cent(20_000)), &wer).unwrap();
    });
    let a = k.anfrage(&[("A-000001", 1)]);
    let summe = stand(&mut d, &a, &z).pruefsumme;
    let mut cfg: postgres::Config = d.admin_url.parse().unwrap();
    cfg.dbname(&d.name);
    let los = std::sync::Barrier::new(2);
    std::thread::scope(|s| {
        for wer in [k.inhaber, k.besteller] {
            let mut a = a.clone();
            a.besteller = Besteller::Benutzer(wer);
            let (cfg, los, z, summe) = (&cfg, &los, &z, &summe);
            s.spawn(move || {
                let mut c = cfg.connect(NoTls).unwrap();
                los.wait();
                let mut tx = c.transaction().unwrap();
                tx.batch_execute("SET LOCAL ROLE ppc_core").unwrap();
                auftrag::bestellen(&mut tx, &a, summe, Uuid::new_v4(), &ALLES, z).unwrap();
                tx.commit().unwrap();
            });
        }
    });
    assert_eq!(anzahl(&mut d, "auftrag.bestellung"), 1);
    assert_eq!(bestellen(&mut d, &a, &z).1, Status::WartetFirma);
}

/// RF-10, deadlines (O-91): hint after 10 days, end after 14 days; PPC urgent after 1 working day, end
/// after 2.
#[test]
fn rf_10_fristen_erloschen() {
    let mut d = db!();
    sortiment(&mut d);
    eigener_bestand(&mut d, "A-000001", 1);
    eigener_bestand(&mut d, "A-000002", 1);
    let k = kunde_neu(&mut d);
    let z = zeit(1);
    let ablaufen = |d: &mut TestDb, stunden: i64| {
        d.als("ppc_core", |tx| {
            auftrag::fristen_ablaufen(tx, &zeit(stunden)).unwrap()
        })
    };
    let (ppc, _) = bestellen(&mut d, &k.anfrage(&[("A-000002", 1)]), &z);
    let k2 = kunde_neu(&mut d);
    d.als("ppc_core", |tx| {
        let wer = Akteur::Benutzer(k2.inhaber);
        kunde::budget_setzen(tx, &k2.nr, Some(k2.besteller), Some(Cent(0)), &wer).unwrap();
    });
    let (firma, _) = bestellen(&mut d, &k2.anfrage(&[("A-000001", 1)]), &z);

    assert!(ablaufen(&mut d, 2).is_empty());
    let prio = |d: &mut TestDb| punkt(d, Typ::BestellungFreigabe, &ppc).unwrap().prioritaet;
    assert_eq!(prio(&mut d), Prioritaet::Normal);
    assert!(ablaufen(&mut d, 25).is_empty());
    assert_eq!(prio(&mut d), Prioritaet::Dringend);
    assert_eq!(ablaufen(&mut d, 49), [ppc.as_str()]);
    assert_eq!(status(&mut d, &ppc), Status::Erloschen);
    assert_eq!(reserviert(&mut d, &ppc), (0, 0));
    assert!(punkt(&mut d, Typ::BestellungFreigabe, &ppc).is_none());

    let hinweis = Typ::FirmenfreigabeUeberfaellig;
    assert!(punkt(&mut d, hinweis, &firma).is_none());
    assert!(ablaufen(&mut d, 10 * 24 + 2).is_empty());
    let p = punkt(&mut d, hinweis, &firma).unwrap();
    assert_eq!(p.daten["kundennummer"], k2.nr);
    // Too late, even if the timetable has not run yet.
    let e = fehler(&mut d, |tx| {
        let wer = Akteur::Benutzer(k2.inhaber);
        auftrag::firmenfreigabe(tx, &firma, &wer, true, "", &zeit(14 * 24 + 1))
    });
    assert!(e.contains("abgelaufen"), "{e}");
    assert_eq!(ablaufen(&mut d, 14 * 24 + 1), [firma.as_str()]);
    assert_eq!(reserviert(&mut d, &firma), (0, 0));
    assert!(punkt(&mut d, hinweis, &firma).is_none());
    assert!(ablaufen(&mut d, 15 * 24).is_empty());
    ohne_personen(&mut d);
}

/// The customer withdraws before acceptance, PPC cancels afterwards.
#[test]
fn zurueckziehen_und_stornieren() {
    let mut d = db!();
    sortiment(&mut d);
    eigener_bestand(&mut d, "A-000001", 2);
    let k = kunde_neu(&mut d);
    let fremd = kunde_neu(&mut d);
    let z = zeit(1);
    let (wartet, _) = bestellen(&mut d, &k.anfrage(&[("A-000002", 1)]), &z);
    let e = fehler(&mut d, |tx| {
        auftrag::zurueckziehen(tx, &wartet, fremd.inhaber, &z)
    });
    assert_eq!(e, "keine Berechtigung");
    d.als("ppc_core", |tx| {
        auftrag::zurueckziehen(tx, &wartet, k.besteller, &z).unwrap();
    });
    assert_eq!(status(&mut d, &wartet), Status::Zurueckgezogen);

    let (fest, s) = bestellen(&mut d, &k.anfrage(&[("A-000001", 2)]), &z);
    assert_eq!(s, Status::Angenommen);
    fehler(&mut d, |tx| {
        auftrag::zurueckziehen(tx, &fest, k.besteller, &z)
    });
    // Level 3 needs the passkey.
    fehler(&mut d, |tx| {
        auftrag::stornieren(tx, &fest, &admin("wolfgang"), "Irrtum", &z)
    });
    d.als("ppc_core", |tx| {
        auftrag::stornieren(tx, &fest, &stufe3(), "Irrtum", &z).unwrap();
    });
    assert_eq!(status(&mut d, &fest), Status::Storniert);
    assert_eq!(reserviert(&mut d, &fest), (0, 0));
    let r = d.als("ppc_core", |tx| {
        lager::verfuegbarkeit(tx, "A-000001", &z).unwrap()
    });
    assert_eq!(r, ppc_lager::Verfuegbarkeit::AufLager { menge: 2 });
}

/// VK-14: quantity scale. Customer discount and fixed price, never below the minimum surcharge (8 %).
#[test]
fn kundenkondition_mit_untergrenze() {
    let mut d = db!();
    sortiment(&mut d);
    let k = kunde_neu(&mut d);
    let z = zeit(1);
    let a = k.anfrage(&[("A-000001", 1)]);
    let mut mit = |fuer: Geltung<'_>, kond: Option<Kondition>| {
        d.als("ppc_core", |tx| {
            kunde::kondition_setzen(tx, &k.nr, fuer, kond, "Vereinbarung", &stufe3(), &z).unwrap();
        });
        stand(&mut d, &a, &z).positionen[0].einzel_netto
    };
    assert_eq!(
        mit(Geltung::Alles, Some(Kondition::Rabatt(Bp(200)))),
        Cent(11_270)
    );
    let art = Geltung::Artikel("A-000001");
    assert_eq!(
        mit(art, Some(Kondition::Festpreis(Cent(11_000)))),
        Cent(11_000)
    );
    assert_eq!(
        mit(art, Some(Kondition::Festpreis(Cent(9_000)))),
        Cent(10_800)
    );
    assert_eq!(mit(art, None), Cent(11_270));
    assert_eq!(mit(Geltung::Alles, None), Cent(11_500));

    // A scale from 11 pieces: 10 pieces still cost the normal price.
    preisliste(&mut d, "100,00", 50, &z);
    d.client
        .execute(
            "INSERT INTO preis.staffel (artikelnummer, ab_menge, rabatt_bp) VALUES ('A-000001', 11, 100)",
            &[],
        )
        .unwrap();
    for (menge, preis) in [(10, 11_500), (11, 11_385)] {
        let ks = stand(&mut d, &k.anfrage(&[("A-000001", menge)]), &z);
        assert_eq!(ks.positionen[0].einzel_netto, Cent(preis));
    }
}

/// VK-07: budget 0, every order needs approval. RF-12: the price stays fixed while waiting.
/// VK-09: rejection by the company.
#[test]
fn vk_07_rf_12_vk_09_budget_null() {
    let mut d = db!();
    sortiment(&mut d);
    eigener_bestand(&mut d, "A-000001", 2);
    let k = kunde_neu(&mut d);
    let z = zeit(1);
    let inhaber = Akteur::Benutzer(k.inhaber);
    d.als("ppc_core", |tx| {
        kunde::budget_setzen(tx, &k.nr, None, Some(Cent(0)), &inhaber).unwrap();
    });
    let a = k.anfrage(&[("A-000001", 1)]);
    let (ja, s) = bestellen(&mut d, &a, &z);
    assert_eq!(s, Status::WartetFirma);
    let (nein, _) = bestellen(&mut d, &a, &z);

    preisliste(&mut d, "103,00", 5, &z);
    d.als("ppc_core", |tx| {
        db::preis_berechnen(tx, "A-000001", &Schwellen::default(), &z).unwrap();
        assert_eq!(
            auftrag::firmenfreigabe(tx, &ja, &inhaber, true, "", &z).unwrap(),
            Status::Angenommen
        );
        assert_eq!(
            auftrag::firmenfreigabe(tx, &nein, &inhaber, false, "", &z).unwrap(),
            Status::Erloschen
        );
    });
    assert_eq!(stand(&mut d, &a, &z).netto, Cent(11_845));
    let b = d.als("ppc_core", |tx| auftrag::lesen(tx, &ja).unwrap());
    assert_eq!(b.brutto, Cent(13_800));
    assert_eq!(reserviert(&mut d, &ja), (0, 1));
    assert_eq!(reserviert(&mut d, &nein), (0, 0));
    assert_eq!(
        ereignisse(&mut d, &nein)[2..],
        ["FIRMENFREIGABE_ABGELEHNT", "BESTELLUNG_ERLOSCHEN"]
    );
}

/// DSG-01: open orders stop the deletion; afterwards B is gone and A is locked until its date.
#[test]
fn dsg_01_loeschantrag_mit_bestellung() {
    let mut d = db!();
    sortiment(&mut d);
    let k = kunde_neu(&mut d);
    let z = zeit(1);
    let (nr, _) = bestellen(&mut d, &k.anfrage(&[("A-000001", 1)]), &z);
    let l = d.als("ppc_core", |tx| {
        kunde::loeschen(tx, &k.nr, [1; 32], None, &z).unwrap()
    });
    let Loeschung::Offen(o) = l else {
        panic!("{l:?}")
    };
    assert_eq!((o.bestellungen, o.betrag), (vec![nr.clone()], Cent(13_800)));
    assert_eq!(anzahl(&mut d, "kunde.konto"), 1);

    let l = d.als("ppc_core", |tx| {
        auftrag::stornieren(tx, &nr, &stufe3(), "Löschantrag", &z).unwrap();
        kunde::loeschen(tx, &k.nr, [1; 32], Some(&admin("wolfgang")), &z).unwrap()
    });
    let Loeschung::Erledigt(b) = l else {
        panic!("{l:?}")
    };
    assert_eq!(b.gesperrte_bestellungen, 1);
    assert_eq!(b.gesperrt_bis, Some(jiff::civil::date(2034, 12, 31)));
    for leer in [
        "kunde.konto",
        "kunde.benutzer",
        "kunde.adresse",
        "auftrag.angaben",
    ] {
        assert_eq!(anzahl(&mut d, leer), 0, "{leer}");
    }
    assert_eq!(anzahl(&mut d, "auftrag.bestellung"), 1);
    ohne_personen(&mut d);

    // The locked data holds what an audit needs, but the shop cannot read it.
    let daten: String = d
        .client
        .query_one("SELECT daten::text FROM kunde_gesperrt.zuordnung", &[])
        .unwrap()
        .get(0);
    assert!(
        daten.contains("Musterbetrieb Geheim") && daten.contains(&nr),
        "{daten}"
    );
    let mut tx = d.client.transaction().unwrap();
    tx.batch_execute("SET LOCAL ROLE ppc_core").unwrap();
    assert!(
        tx.query("SELECT daten FROM kunde_gesperrt.zuordnung", &[])
            .is_err()
    );
    drop(tx);
    // Neither early nor by a wrong date of the caller.
    d.als("ppc_core", |tx| {
        assert!(kunde::gesperrte_aufraeumen(tx, &z).unwrap().is_empty());
    });
    let e = fehler(&mut d, |tx| {
        let falsch = Zeit {
            jetzt: z.jetzt,
            datum: jiff::civil::date(2035, 1, 1),
        };
        kunde::gesperrte_aufraeumen(tx, &falsch)
    });
    assert!(e.contains("gesperrt"), "{e}");
}

fn offene(d: &mut TestDb, typ: Typ) -> Vec<aufgabe::Punkt> {
    d.als("ppc_core", |tx| aufgabe::offene(tx).unwrap())
        .into_iter()
        .filter(|p| p.typ == typ)
        .collect()
}

/// A-AUF-04: a fixed price below the minimum surcharge raises a warning with a ticket, once.
#[test]
fn preis_unter_mindestaufschlag_meldet_sich() {
    let mut d = db!();
    sortiment(&mut d);
    let k = kunde_neu(&mut d);
    let z = zeit(1);
    let a = k.anfrage(&[("A-000001", 1)]);
    let festpreis = |d: &mut TestDb, cent: Option<i64>| {
        d.als("ppc_core", |tx| {
            let p = cent.map(|c| Kondition::Festpreis(Cent(c)));
            let art = Geltung::Artikel("A-000001");
            kunde::kondition_setzen(tx, &k.nr, art, p, "Vereinbarung", &stufe3(), &z).unwrap();
        });
    };
    // Cost 100.00 + 8 % = 108.00: exactly the limit is fine.
    festpreis(&mut d, Some(10_800));
    stand(&mut d, &a, &z);
    assert!(offene(&mut d, Typ::Mindestaufschlag).is_empty());

    festpreis(&mut d, Some(9_000));
    assert_eq!(
        stand(&mut d, &a, &z).positionen[0].einzel_netto,
        Cent(10_800)
    );
    let (_, s) = bestellen(&mut d, &a, &z);
    assert_eq!(s, Status::Angenommen);
    let p = offene(&mut d, Typ::Mindestaufschlag);
    assert_eq!(p.len(), 1);
    assert_eq!(p[0].daten["kundennummer"], k.nr);
    assert!(
        p[0].satz.contains("90,00 €") && p[0].satz.contains("108,00 €"),
        "{}",
        p[0].satz
    );
    // The ticket goes out with the next run of `tickets-senden`.
    assert_eq!(
        anzahl(
            &mut d,
            "aufgabe.punkt WHERE typ = 'mindestaufschlag' AND ticket_status = 'ausstehend'"
        ),
        1
    );

    // Left as it is: no new ticket for the same prices, but one for a new price.
    d.als("ppc_core", |tx| {
        aufgabe::abschliessen(
            tx,
            &p[0].nummer,
            &aufgabe::Abschluss::Erledigt {
                entscheidung: "belassen".into(),
                admin: "wolfgang".into(),
                admin_event: None,
            },
            z.jetzt,
            z.datum,
        )
        .unwrap();
    });
    stand(&mut d, &a, &z);
    assert!(offene(&mut d, Typ::Mindestaufschlag).is_empty());
    festpreis(&mut d, Some(8_000));
    stand(&mut d, &a, &z);
    assert_eq!(offene(&mut d, Typ::Mindestaufschlag).len(), 1);
    // Condition corrected: the point closes itself.
    festpreis(&mut d, None);
    stand(&mut d, &a, &z);
    assert!(offene(&mut d, Typ::Mindestaufschlag).is_empty());
    ohne_personen(&mut d);
}

/// A-AUF-07, A-AUF-11: 2,000 € on invoice, 0.5 m³, 250 kg per order, more only by agreement.
#[test]
fn hoechstgrenzen_je_bestellung() {
    let mut d = db!();
    sortiment(&mut d);
    eigener_bestand(&mut d, "A-000001", 100);
    let k = kunde_mit(
        &mut d,
        Kundenart::Firma,
        Regel {
            sofortannahme: true,
            ..Regel::default()
        },
    );
    let z = zeit(1);
    let texte = |d: &mut TestDb, menge, z: &Zeit| -> Vec<String> {
        stand(d, &k.anfrage(&[("A-000001", menge)]), z)
            .befunde
            .into_iter()
            .map(|b| format!("{} {}", b.pruefung, b.text))
            .collect()
    };
    let masse = |d: &mut TestDb, m: db::Versandmasse| {
        d.als("ppc_core", |tx| {
            db::versandmasse_setzen(tx, "A-000001", &m, "w", &z).unwrap();
        });
    };
    // 14 × 138.00 = 1,932.00; 15 × 138.00 = 2,070.00.
    assert!(texte(&mut d, 14, &z).is_empty());
    assert_eq!(
        texte(&mut d, 15, &z),
        [
            "K-17 Über der Höchstgrenze von 2.000,00 € auf Rechnung je Bestellung: bitte mit PPC vereinbaren"
        ]
    );
    // Ten pieces of 25 kg are exactly 250 kg, ten of 0.05 m³ exactly 0.5 m³.
    let schwer = db::Versandmasse {
        gewicht_g: 25_000,
        laenge_mm: 500,
        breite_mm: 500,
        hoehe_mm: 200,
    };
    masse(&mut d, schwer);
    assert!(texte(&mut d, 10, &z).is_empty());
    let t = texte(&mut d, 11, &z);
    assert_eq!(t.len(), 2, "{t:?}");
    assert!(t[0].starts_with("K-05") && t[0].contains("0,5 m³"), "{t:?}");
    assert!(t[1].starts_with("K-05") && t[1].contains("250 kg"), "{t:?}");

    // Agreement for this customer until 2 February. It needs level 3.
    let v = Vereinbarung {
        betrag: Some(Cent(300_000)),
        volumen_cm3: Some(1_000_000),
        gewicht_g: Some(400_000),
        gueltig_bis: jiff::civil::date(2027, 2, 2),
    };
    fehler(&mut d, |tx| {
        kunde::vereinbarung_setzen(tx, &k.nr, Some(&v), "Projekt", &admin("wolfgang"), &z)
    });
    d.als("ppc_core", |tx| {
        kunde::vereinbarung_setzen(tx, &k.nr, Some(&v), "Projekt", &stufe3(), &z).unwrap();
    });
    assert!(texte(&mut d, 15, &z).is_empty());
    assert_eq!(texte(&mut d, 15, &zeit(49)).len(), 3);

    // The general limits can be changed as well.
    d.als("ppc_core", |tx| {
        let mut g = vorgabe::hoechstgrenzen(tx).unwrap();
        g.rechnung = Cent(100_000);
        vorgabe::hoechstgrenzen_setzen(tx, &g, "Test", &stufe3(), &z).unwrap();
    });
    assert_eq!(texte(&mut d, 8, &zeit(49)).len(), 1);

    // Goods without weight and dimensions cannot be checked.
    d.client
        .execute(
            "UPDATE katalog.artikel SET gewicht_g = NULL, laenge_mm = NULL, breite_mm = NULL, hoehe_mm = NULL",
            &[],
        )
        .unwrap();
    assert_eq!(
        texte(&mut d, 1, &z),
        ["K-05 A-000001: Gewicht und Maße fehlen noch"]
    );
}

/// Chapter 44 §1, 51: no sale without valid evidence; the order keeps revision, source and
/// evidence; approval and shipping check again.
#[test]
fn nachweis_sperrt_position() {
    let mut d = db!();
    sortiment(&mut d);
    eigener_bestand(&mut d, "A-000001", 1);
    let k = kunde_neu(&mut d);
    let z = zeit(1);
    let a = k.anfrage(&[("A-000001", 2)]);
    let grund = |d: &mut TestDb, z: &Zeit| {
        let ks = stand(d, &a, z);
        assert_eq!(pruefungen(&ks)[0], "K-02");
        assert!(!ks.bestellbar() && ks.positionen.is_empty());
        ks.befunde[0].text.clone()
    };
    let (nr, _) = bestellen(&mut d, &a, &z);
    let r = d
        .client
        .query_one(
            "SELECT p.artikel_revision, p.lieferant, n.ampel, r.daten->>'name', p.nachweis
               FROM auftrag.position p JOIN katalog.nachweis n ON n.id = p.nachweis
               JOIN katalog.artikel_revision r
                 ON r.artikelnummer = p.artikelnummer AND r.revision = p.artikel_revision
              WHERE p.bestellung = $1",
            &[&nr],
        )
        .unwrap();
    assert_eq!(
        (r.get(0), r.get(1), r.get(2), r.get(3)),
        (2, "api", "gruen", "Testartikel A-000001")
    );
    // Shipping: Monday 10:00 yes, Friday no.
    d.als("ppc_core", |tx| {
        auftrag::versand_pruefen(tx, &nr, &z).unwrap()
    });
    let e = fehler(&mut d, |tx| {
        auftrag::versand_pruefen(tx, &nr, &zeit(4 * 24 + 1))
    });
    assert_eq!(e, "Versand erst wieder ab 08.02.2027 09:00");

    // Waiting for PPC while a new check comes back red.
    let (wartet, s) = bestellen(&mut d, &k.anfrage(&[("A-000002", 1)]), &z);
    assert_eq!(s, Status::WartetPpc);
    d.als("ppc_core", |tx| {
        pruefen(tx, "A-000001", Ampel::Red, 30, &z);
        pruefen(tx, "A-000002", Ampel::Red, 30, &z);
    });
    assert!(grund(&mut d, &z).contains("von CRADiPa für dieses Land gesperrt"));
    let e = fehler(&mut d, |tx| auftrag::versand_pruefen(tx, &nr, &z));
    assert!(e.contains("gesperrt"), "{e}");
    let e = fehler(&mut d, |tx| {
        auftrag::ppc_freigabe(tx, &wartet, &admin("wolfgang"), true, "Ja", &z)
    });
    assert!(e.contains("gesperrt"), "{e}");
    let e = fehler(&mut d, |tx| {
        db::status_setzen(tx, "A-000001", "aktiv", "w", &z)
    });
    assert!(e.contains("nicht veröffentlichbar"), "{e}");
    d.als("ppc_core", |tx| {
        assert_eq!(nachweis::lage_melden(tx, &z).unwrap(), 2);
    });
    let p = offene(&mut d, Typ::Pflichten);
    assert_eq!(p.len(), 2);
    assert_eq!(p[0].prioritaet, Prioritaet::Dringend);
    assert_eq!(p[0].daten["offene_bestellungen"], 1);

    // Green again: the points close themselves. Three days before the end a new one appears, and
    // at the end the item is locked.
    d.als("ppc_core", |tx| {
        pruefen(tx, "A-000001", Ampel::Green, 10, &z);
        pruefen(tx, "A-000002", Ampel::Yellow, 30, &z);
        assert_eq!(nachweis::lage_melden(tx, &z).unwrap(), 0);
    });
    let p = offene(&mut d, Typ::Pflichten);
    assert_eq!(p.len(), 1);
    assert!(p[0].satz.contains("Hinweisen aus CRADiPa"), "{}", p[0].satz);
    assert!(stand(&mut d, &a, &z).positionen.len() == 1);
    d.als("ppc_core", |tx| {
        assert_eq!(nachweis::lage_melden(tx, &zeit(1 + 7 * 24)).unwrap(), 0);
    });
    assert_eq!(offene(&mut d, Typ::Pflichten).len(), 2);
    let ende = zeit(1 + 10 * 24);
    assert!(grund(&mut d, &ende).contains("Nachweis abgelaufen"));

    // Another part number is another product; a new description is not.
    let lage = |d: &mut TestDb, sql: &str| {
        d.client
            .execute(
                &format!("UPDATE katalog.artikel SET {sql} WHERE artikelnummer = 'A-000001'"),
                &[],
            )
            .unwrap();
        d.als("ppc_core", |tx| {
            nachweis::stand(tx, "A-000001", "AT", z.jetzt).unwrap().lage
        })
    };
    assert_eq!(lage(&mut d, "beschreibung = 'Neu'"), Lage::Gruen);
    assert_eq!(lage(&mut d, "mpn = 'D-9'"), Lage::Veraltet);
    // Price and status are not part of the revision: created, dimensions, description, number.
    assert_eq!(lage(&mut d, "status = 'aktiv'"), Lage::Veraltet);
    assert_eq!(
        anzahl(
            &mut d,
            "katalog.artikel_revision WHERE artikelnummer = 'A-000001'"
        ),
        4
    );
    // Revisions and evidence cannot be changed.
    for sql in [
        "UPDATE katalog.artikel_revision SET revision = 9",
        "DELETE FROM katalog.nachweis",
    ] {
        assert!(d.client.execute(sql, &[]).is_err(), "{sql}");
    }
    let e = ppc_db::migration::zuruecknehmen(&mut d.client).unwrap_err();
    assert!(e.to_string().contains("Rückbau von 0025 verweigert"), "{e}");
}

/// A-AUF-06, A-AUF-10: PPC can be reached Monday to Thursday 9:00 to 17:00.
#[test]
fn erreichbarkeit_frist_und_neue_benutzer() {
    let mut d = db!();
    sortiment(&mut d);
    eigener_bestand(&mut d, "A-000002", 1);
    let k = kunde_neu(&mut d);
    // Thursday 10:00: the two days are Monday and Tuesday.
    let donnerstag = zeit(3 * 24 + 1);
    let (nr, _) = bestellen(&mut d, &k.anfrage(&[("A-000002", 1)]), &donnerstag);
    let frist = d.als("ppc_core", |tx| {
        auftrag::lesen(tx, &nr).unwrap().erlischt_am
    });
    assert_eq!(frist, Some("2027-02-09T09:00:00Z".parse().unwrap()));

    let freitag = zeit(4 * 24 + 1);
    let anlegen = |tx: &mut Transaction<'_>, wer: &Akteur<'_>| {
        kunde::benutzer_anlegen(
            tx,
            &k.nr,
            "Neu Geheim",
            "neu@example.test",
            Rolle::Leser,
            None,
            wer,
            &freitag,
        )
    };
    let e = fehler(&mut d, |tx| anlegen(tx, &Akteur::Benutzer(k.inhaber)));
    assert_eq!(
        e,
        "Neue Benutzer lassen sich wieder ab 08.02.2027 09:00 anlegen"
    );
    // PPC can do it at any time, and the customer as soon as Friday is opened.
    d.als("ppc_core", |tx| {
        let mut e = vorgabe::erreichbarkeit(tx).unwrap();
        e.tage.push(5);
        vorgabe::erreichbarkeit_setzen(tx, &e, "Freitag offen", &stufe3(), &freitag).unwrap();
        assert_eq!(vorgabe::erreichbarkeit(tx).unwrap(), e);
        anlegen(tx, &Akteur::Benutzer(k.inhaber)).unwrap();
    });
}
