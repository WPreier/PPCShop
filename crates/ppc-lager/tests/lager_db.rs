// Co-author: OpenAI Codex
//! Database tests for carriers, warehouse rules, availability K-07, reservations, reorder proposal
//! and open points (migration 0008; chap. 38, 47 G-04, 48 §2 and §3; RF-29, LAG-01).
//!
//! Wie `ppc-katalog/tests/katalog_db.rs`: need `PPC_TEST_DATABASE_URL` (Superuser), otherwise
//! skipped; with `PPC_DB_PFLICHT=1` Duty.

#![allow(clippy::unwrap_used)]

use jiff::{SignedDuration, Timestamp};
use postgres::{Client, NoTls, Transaction};
use ppc_aufgabe::{self as aufgabe, Gemeldet, Prioritaet, Typ};
use ppc_db::migration;
use ppc_db::protokoll::Bestaetigung;
use ppc_katalog::artikel::{Artikel, Gruppe, Hersteller};
use ppc_katalog::db::{self, Admin, Ergebnis, Zeit};
use ppc_katalog::feed::Format;
use ppc_lager::db::{self as lager, Eingang, Umlagerung};
use ppc_lager::{Lagerregel, Verfuegbarkeit};
use ppc_preis::kalkulation::Rundung;
use ppc_preis::schutz::Schwellen;
use ppc_preis::{Betrag, Bp, UST_AT};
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

fn format() -> Format {
    serde_json::from_value(serde_json::json!({
        "spalten": {
            "haendlernummer": "Artikelnr", "ek_netto": "EK", "bestand": "Lager",
            "gtin": "EAN", "mpn": "Herstellernr", "bezeichnung": "Bezeichnung",
            "lieferzeit_tage": "Lieferzeit"
        }
    }))
    .unwrap()
}

const KOPF: &str = "Artikelnr;EAN;Herstellernr;Bezeichnung;EK;Lager;Lieferzeit\n";

fn liste(zeilen: &[(&str, &str, &str, i32)]) -> Vec<u8> {
    let mut s = KOPF.to_string();
    for (nr, ean, ek, lager) in zeilen {
        s.push_str(&format!("{nr};{ean};;Artikel {nr};{ek};{lager};2\n"));
    }
    s.into_bytes()
}

fn artikel(nr: &str, gtin: Option<&str>, mpn: &str) -> Artikel {
    Artikel {
        artikelnummer: nr.into(),
        gtin: gtin.map(Into::into),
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
    }
}

/// Manufacturer, group (15 % surcharge, 8 % minimum, rounding to cent, so that the percentage
/// calculation remains accurate in the test), two suppliers.
fn stammdaten(d: &mut TestDb) {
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
        db::lieferant_anlegen(tx, "api", "API Distribution", 100, 60, Betrag(0), &format())
            .unwrap();
        db::lieferant_anlegen(tx, "teuer", "Zweitlieferant", 300, 60, Betrag(0), &format())
            .unwrap();
    });
}

fn admin() -> Admin {
    Admin {
        name: "wolfgang".into(),
        bestaetigung: Bestaetigung::Keine,
        it_ticket_id: None,
    }
}

fn einlesen(d: &mut TestDb, daten: &[u8], z: &Zeit) {
    d.als("ppc_feed", |tx| {
        db::preisliste_einlesen(tx, "api", daten, z).unwrap();
    });
}

fn anzahl(c: &mut Client, typ: &str) -> i64 {
    c.query_one(
        "SELECT count(*) FROM journal.ereignis WHERE event_type = $1",
        &[&typ],
    )
    .unwrap()
    .get(0)
}

fn eingang(nr: &str, ort: &str, menge: i32, bestellung: Option<Uuid>) -> Eingang {
    Eingang {
        artikelnummer: nr.into(),
        lager: "pilgersdorf".into(),
        lagerort: ort.into(),
        menge,
        bestellung,
        kontrolleur: "wolfgang".into(),
        anmerkung: "Karton unbeschädigt".into(),
    }
}

fn verf(d: &mut TestDb, nr: &str, z: &Zeit) -> Verfuegbarkeit {
    d.als("ppc_core", |tx| lager::verfuegbarkeit(tx, nr, z).unwrap())
}

fn punkt(d: &mut TestDb, nr: &str) -> Option<aufgabe::Punkt> {
    d.als("ppc_core", |tx| {
        aufgabe::offener(
            tx,
            Typ::Mindestlager,
            &lager::lager_bezug(nr, "pilgersdorf"),
        )
        .unwrap()
    })
}

/// Items with price: Feed with inventory 5, assignment, first price released.
fn artikel_mit_preis(d: &mut TestDb, z: &Zeit) {
    d.als("ppc_core", |tx| {
        db::artikel_anlegen(
            tx,
            &artikel("A-000001", Some("4043619838691"), "21KS"),
            "w",
            z,
        )
        .unwrap();
        // Chapter 48 §3.1: not available without the rule of storage.
        let e = db::status_setzen(tx, "A-000001", "aktiv", "w", z).unwrap_err();
        assert!(e.contains("Lagerregel fehlt für pilgersdorf"), "{e}");
        lager::lagerort_anlegen(tx, "pilgersdorf", "R1-01", "Regal 1 Fach 1").unwrap();
        lager::lagerort_anlegen(tx, "pilgersdorf", "R1-02", "Regal 1 Fach 2").unwrap();
        lager::lagerregel_setzen(
            tx,
            "A-000001",
            "pilgersdorf",
            &Lagerregel::Mindestlager {
                mindest: 2,
                ziel: 6,
                verpackungseinheit: 2,
            },
            &admin(),
            z,
        )
        .unwrap();
        db::status_setzen(tx, "A-000001", "aktiv", "w", z).unwrap();
    });
    // Not in sale without price.
    assert_eq!(verf(d, "A-000001", z), Verfuegbarkeit::NichtImVerkauf);
    einlesen(d, &liste(&[("D-1", "4043619838691", "1000,00", 5)]), z);
    d.als("ppc_core", |tx| {
        db::zuordnungen_vorschlagen(tx, "api").unwrap();
        db::zuordnung_bestaetigen(tx, "api", "D-1", "A-000001", "w", z).unwrap();
        let Ergebnis::Vorgeschlagen { id, .. } =
            db::preis_berechnen(tx, "A-000001", &Schwellen::default(), z).unwrap()
        else {
            panic!()
        };
        let stufe3 = Admin {
            bestaetigung: Bestaetigung::Passkey,
            ..admin()
        };
        db::vorschlag_freigeben(tx, id, &stufe3, z).unwrap();
    });
}

#[test]
fn k_07_reservierung_mindestlager_nachbestellung() {
    let mut d = db!();
    stammdaten(&mut d);
    let z0 = zeit(0);
    artikel_mit_preis(&mut d, &z0);

    // Minimum Camp 2 at inventory 0: point ‘Principally'. After the feed run (ppc-core price
    // calculation then checks the minimum stock) with proposal 6 pieces at api.
    d.als("ppc_core", |tx| {
        let g = lager::mindestlager_pruefen(tx, "A-000001", &z0).unwrap();
        assert!(matches!(g[..], [Gemeldet::Aktualisiert(_)]), "{g:?}");
    });
    let p = punkt(&mut d, "A-000001").unwrap();
    assert_eq!(p.prioritaet, Prioritaet::Dringend);
    assert_eq!(p.daten["menge"], 6);
    assert_eq!(p.daten["lieferant"], "api");
    assert_eq!(p.admin_stufe, 2);

    // Own inventory 0, supplier 5 → "Available in 2 to 4 days".
    assert_eq!(
        verf(&mut d, "A-000001", &z0).text(),
        "Lieferbar in 2 bis 4 Tagen"
    );

    // Incoming goods 3 → "In stock (3 pieces)" , point lapses.
    d.als("ppc_core", |tx| {
        lager::wareneingang(tx, &eingang("A-000001", "R1-01", 3, None), &z0).unwrap();
    });
    assert_eq!(
        verf(&mut d, "A-000001", &z0),
        Verfuegbarkeit::AufLager { menge: 3 }
    );
    assert!(punkt(&mut d, "A-000001").is_none());

    // Reservation 5: 3 from own inventory, 2 to procure; expiration in 24 h (G-04).
    let ablauf = z0.jetzt + SignedDuration::from_hours(24);
    let r = d.als("ppc_core", |tx| {
        lager::reservieren(tx, "A-000001", 5, "BESTELLUNG:B-1", ablauf, &z0).unwrap()
    });
    assert_eq!((r.eigen, r.zu_beschaffen, r.ids.len()), (3, 2, 1));
    assert!(matches!(
        verf(&mut d, "A-000001", &z0),
        Verfuegbarkeit::Lieferbar { .. }
    ));
    let p = punkt(&mut d, "A-000001").unwrap();
    assert_eq!(p.prioritaet, Prioritaet::Dringend);

    // RF-29: Supplier reports 0 → "Currently not ordered.
    let z1 = zeit(1);
    einlesen(
        &mut d,
        &liste(&[("D-1", "4043619838691", "1000,00", 0)]),
        &z1,
    );
    let v = verf(&mut d, "A-000001", &z1);
    assert_eq!(v, Verfuegbarkeit::DerzeitNichtBestellbar);
    assert!(!v.bestellbar());

    // G-04: Time limit after 25 hours frees the reservation.
    let z25 = zeit(25);
    let frei = d.als("ppc_core", |tx| {
        lager::reservierungen_ablaufen(tx, &z25).unwrap()
    });
    assert_eq!(frei, r.ids);
    assert_eq!(
        verf(&mut d, "A-000001", &z25),
        Verfuegbarkeit::AufLager { menge: 3 }
    );
    assert!(punkt(&mut d, "A-000001").is_none());

    // Reservierung 2 → frei 1 < 2: Punkt „normal“, Vorschlag 6 − 1 = 5 → VE 2 → 6.
    let r2 = d.als("ppc_core", |tx| {
        lager::reservieren(
            tx,
            "A-000001",
            2,
            "BESTELLUNG:B-2",
            z25.jetzt + SignedDuration::from_hours(24),
            &z25,
        )
        .unwrap()
    });
    let p = punkt(&mut d, "A-000001").unwrap();
    assert_eq!(p.prioritaet, Prioritaet::Normal);
    assert_eq!(p.daten["menge"], 6);
    // api reports 0 and is not a candidate: proposal without supplier.
    assert_eq!(p.daten["lieferant"], serde_json::Value::Null);

    // Cancel until tomorrow: a new message will not open it again.
    let morgen = z25.datum.tomorrow().unwrap();
    d.als("ppc_core", |tx| {
        aufgabe::zurueckstellen(tx, &p.nummer, morgen, "wolfgang", z25.jetzt).unwrap();
        let g = lager::mindestlager_pruefen(tx, "A-000001", &z25).unwrap();
        assert_eq!(g, vec![Gemeldet::Zurueckgestellt(p.nummer.clone())]);
        aufgabe::ticket::vorbereiten(tx, z25.jetzt).unwrap();
        let stand = aufgabe::ticket::Stand {
            ticket_id: "IT-2027-0007".into(),
            shop_ref: p.nummer.clone(),
            status: aufgabe::ticket::Status::Offen,
            link: None,
        };
        aufgabe::ticket::eintragen(tx, &p.nummer, &stand, z25.jetzt).unwrap();
    });

    // Confirmation without supplier is not possible; with api: order 6, point done.
    let e = d
        .client
        .transaction()
        .map(|mut tx| {
            tx.batch_execute("SET LOCAL ROLE ppc_core").unwrap();
            lager::nachbestellung_bestaetigen(&mut tx, &p.nummer, None, None, &admin(), &z25)
        })
        .unwrap();
    assert!(e.unwrap_err().contains("kein Lieferant"));
    let bestellung = d.als("ppc_core", |tx| {
        lager::nachbestellung_bestaetigen(tx, &p.nummer, None, Some("api"), &admin(), &z25).unwrap()
    });
    let (status, ticket): (String, String) = {
        let r = d
            .client
            .query_one(
                "SELECT p.status, a.it_ticket_id FROM aufgabe.punkt p, journal.admin_aktion a
                  WHERE p.nummer = $1 AND a.aktion = 'lager.nachbestellen'",
                &[&p.nummer],
            )
            .unwrap();
        (r.get(0), r.get(1))
    };
    // The IT ticket ID of the point is given in the Admin action (Ch. 48 §2.3).
    assert_eq!(
        (status.as_str(), ticket.as_str()),
        ("erledigt", "IT-2027-0007")
    );
    // Ordered is ordered: free 1 + open 6 ≥ 2, no new point.
    d.als("ppc_core", |tx| {
        assert!(
            lager::mindestlager_pruefen(tx, "A-000001", &z25)
                .unwrap()
                .is_empty()
        );
    });
    assert!(punkt(&mut d, "A-000001").is_none());

    // Incoming goods to order completes them.
    d.als("ppc_core", |tx| {
        lager::wareneingang(tx, &eingang("A-000001", "R1-02", 6, Some(bestellung)), &z25).unwrap();
        lager::reservierung_fest(tx, r2.ids[0], &z25).unwrap();
    });
    let (st, offen): (String, i32) = {
        let r = d
            .client
            .query_one(
                "SELECT status, offen FROM einkauf.bestellung WHERE id = $1",
                &[&bestellung],
            )
            .unwrap();
        (r.get(0), r.get(1))
    };
    assert_eq!((st.as_str(), offen), ("abgeschlossen", 0));
    assert_eq!(
        verf(&mut d, "A-000001", &z25),
        Verfuegbarkeit::AufLager { menge: 7 }
    );
    assert_eq!(verf(&mut d, "A-000001", &z25).text(), "Auf Lager (7 Stück)");
    // Fixed assignment is not complete.
    let frei = d.als("ppc_core", |tx| {
        lager::reservierungen_ablaufen(tx, &zeit(100)).unwrap()
    });
    assert!(frei.is_empty());

    // Locked (O-94) strikes own stock.
    d.client
        .execute(
            "UPDATE preis.aktuell SET bestellbar = false, sperrgrund = 'mindestaufschlag'",
            &[],
        )
        .unwrap();
    assert_eq!(
        verf(&mut d, "A-000001", &z25).text(),
        "Vorübergehend nicht bestellbar"
    );

    // Journal complete and chain heal.
    assert_eq!(anzahl(&mut d.client, "WARENEINGANG"), 2);
    assert_eq!(anzahl(&mut d.client, "RESERVIERUNG_ANGELEGT"), 2);
    assert_eq!(anzahl(&mut d.client, "RESERVIERUNG_FREIGEGEBEN"), 1);
    assert_eq!(anzahl(&mut d.client, "RESERVIERUNG_FEST"), 1);
    assert_eq!(anzahl(&mut d.client, "LIEFERANTENBESTELLUNG_ANGELEGT"), 1);
    assert_eq!(anzahl(&mut d.client, "LAGERREGEL_GEAENDERT"), 1);
    assert!(anzahl(&mut d.client, "AUFGABE_ANGELEGT") >= 4);
    let kette = ppc_db::journal::lesen(&mut d.client, 1).unwrap();
    ppc_journal::kette::pruefen_ganz(&kette).unwrap();

    assert_eq!(migration::zuruecknehmen(&mut d.client).unwrap(), 25);
    // 0024 refuses as long as a sent ticket exists.
    let e = migration::zuruecknehmen(&mut d.client).unwrap_err();
    assert!(e.to_string().contains("Rückbau von 0024 verweigert"), "{e}");
    d.client.execute("DELETE FROM aufgabe.ticket", &[]).unwrap();
    // Empty 0010 (admin access) and 0009 (stocks) go back first, then 0008 refuses to dismantle due
    // to the storage data.
    assert_eq!(migration::zuruecknehmen(&mut d.client).unwrap(), 24);
    assert_eq!(migration::zuruecknehmen(&mut d.client).unwrap(), 23);
    assert_eq!(migration::zuruecknehmen(&mut d.client).unwrap(), 22);
    assert_eq!(migration::zuruecknehmen(&mut d.client).unwrap(), 21);
    assert_eq!(migration::zuruecknehmen(&mut d.client).unwrap(), 20);
    assert_eq!(migration::zuruecknehmen(&mut d.client).unwrap(), 19);
    assert_eq!(migration::zuruecknehmen(&mut d.client).unwrap(), 18);
    assert_eq!(migration::zuruecknehmen(&mut d.client).unwrap(), 17);
    assert_eq!(migration::zuruecknehmen(&mut d.client).unwrap(), 16);
    assert_eq!(migration::zuruecknehmen(&mut d.client).unwrap(), 15);
    assert_eq!(migration::zuruecknehmen(&mut d.client).unwrap(), 14);
    assert_eq!(migration::zuruecknehmen(&mut d.client).unwrap(), 13);
    assert_eq!(migration::zuruecknehmen(&mut d.client).unwrap(), 12);
    assert_eq!(migration::zuruecknehmen(&mut d.client).unwrap(), 11);
    assert_eq!(migration::zuruecknehmen(&mut d.client).unwrap(), 10);
    assert_eq!(migration::zuruecknehmen(&mut d.client).unwrap(), 9);
    let e = migration::zuruecknehmen(&mut d.client).unwrap_err();
    assert!(e.to_string().contains("Rückbau von 0008 verweigert"), "{e}");
}

#[test]
fn lag_01_umlagerung_korrektur_und_rechte() {
    let mut d = db!();
    stammdaten(&mut d);
    let z = zeit(0);
    d.als("ppc_core", |tx| {
        db::artikel_anlegen(tx, &artikel("A-000002", None, "X1"), "w", &z).unwrap();
        lager::lager_anlegen(tx, "wolkersdorf", "Lager Wolkersdorf", true).unwrap();
        lager::lagerort_anlegen(tx, "pilgersdorf", "R1-01", "").unwrap();
        lager::lagerort_anlegen(tx, "pilgersdorf", "R1-02", "").unwrap();
        lager::lagerort_anlegen(tx, "wolkersdorf", "W-01", "").unwrap();
        lager::lagerregel_setzen(
            tx,
            "A-000002",
            "pilgersdorf",
            &Lagerregel::ExternGenuegt,
            &admin(),
            &z,
        )
        .unwrap();
        // Second store needs its own rule.
        let e = db::status_setzen(tx, "A-000002", "aktiv", "w", &z).unwrap_err();
        assert!(e.contains("wolkersdorf"), "{e}");
        lager::lagerregel_setzen(
            tx,
            "A-000002",
            "wolkersdorf",
            &Lagerregel::ExternGenuegt,
            &admin(),
            &z,
        )
        .unwrap();
        db::status_setzen(tx, "A-000002", "aktiv", "w", &z).unwrap();
        lager::wareneingang(tx, &eingang("A-000002", "R1-01", 5, None), &z).unwrap();
        let r = lager::reservieren(
            tx,
            "A-000002",
            4,
            "BESTELLUNG:B-9",
            z.jetzt + SignedDuration::from_hours(1),
            &z,
        )
        .unwrap();
        assert_eq!(r.eigen, 4);
    });
    // Reserved goods do not leave the warehouse.
    let e = d
        .client
        .transaction()
        .map(|mut tx| {
            lager::umlagern(
                &mut tx,
                "A-000002",
                ("pilgersdorf", "R1-01"),
                ("wolkersdorf", "W-01"),
                2,
                "w",
                &z,
            )
        })
        .unwrap();
    assert!(e.unwrap_err().contains("nur 1 Stück frei"));
    // LAG-01: not available on the move.
    let id = d.als("ppc_core", |tx| {
        let Umlagerung::Unterwegs(id) = lager::umlagern(
            tx,
            "A-000002",
            ("pilgersdorf", "R1-01"),
            ("wolkersdorf", "W-01"),
            1,
            "w",
            &z,
        )
        .unwrap() else {
            panic!()
        };
        assert_eq!(lager::frei(tx, "A-000002").unwrap(), 0);
        assert_eq!(lager::unterwegs(tx, "A-000002").unwrap(), 1);
        id
    });
    d.als("ppc_core", |tx| {
        lager::umlagerung_eingang(tx, id, "w", &z).unwrap();
        assert_eq!(lager::frei(tx, "A-000002").unwrap(), 1);
        assert_eq!(lager::unterwegs(tx, "A-000002").unwrap(), 0);
        // Within a camp: immediately.
        assert_eq!(
            lager::umlagern(
                tx,
                "A-000002",
                ("pilgersdorf", "R1-01"),
                ("pilgersdorf", "R1-02"),
                2,
                "w",
                &z
            )
            .unwrap(),
            Umlagerung::Direkt
        );
        // Count returns 1 instead of 2 at location R1-02: correction with reason, remains free ≥ 0.
        lager::bestand_korrigieren(
            tx,
            "A-000002",
            "pilgersdorf",
            "R1-02",
            1,
            "Zählung",
            &admin(),
            &z,
        )
        .unwrap();
        let s = lager::stand(tx, "A-000002").unwrap();
        let p = s.iter().find(|s| s.lager == "pilgersdorf").unwrap();
        assert_eq!((p.bestand, p.gebunden, p.frei()), (3, 4, 0));
    });
    // More than there is, I can't.
    let e = d
        .client
        .transaction()
        .map(|mut tx| {
            lager::umlagern(
                &mut tx,
                "A-000002",
                ("pilgersdorf", "R1-02"),
                ("pilgersdorf", "R1-01"),
                5,
                "w",
                &z,
            )
        })
        .unwrap();
    assert!(e.unwrap_err().contains("nicht genug Bestand"));
    assert_eq!(anzahl(&mut d.client, "UMLAGERUNG_START"), 1);
    assert_eq!(anzahl(&mut d.client, "UMLAGERUNG_EINGANG"), 1);
    assert_eq!(anzahl(&mut d.client, "UMLAGERUNG"), 1);
    assert_eq!(anzahl(&mut d.client, "BESTAND_KORRIGIERT"), 1);
    // Rights: ppc_feed must not see the camp, no one must delete it.
    for (rolle, sql) in [
        ("ppc_feed", "SELECT count(*) FROM lager.bestand"),
        ("ppc_core", "DELETE FROM lager.bestand"),
        ("ppc_core", "DELETE FROM aufgabe.punkt"),
        ("ppc_verify", "UPDATE lager.bestand SET menge = 0"),
    ] {
        let mut tx = d.client.transaction().unwrap();
        tx.batch_execute(&format!("SET LOCAL ROLE {rolle}"))
            .unwrap();
        let e = tx.batch_execute(sql).unwrap_err();
        assert!(
            e.as_db_error()
                .unwrap()
                .message()
                .contains("permission denied"),
            "{rolle}: {sql}: {e}"
        );
    }
}

#[test]
fn dienstleistung_ohne_lagerregel() {
    let mut d = db!();
    stammdaten(&mut d);
    let z = zeit(0);
    d.als("ppc_core", |tx| {
        db::artikel_anlegen(tx, &artikel("A-000003", None, "SVC"), "w", &z).unwrap();
        ppc_katalog::kompat::art_setzen(tx, "A-000003", "dienstleistung", "w", &z).unwrap();
        db::status_setzen(tx, "A-000003", "aktiv", "w", &z).unwrap();
        let e = lager::lagerregel_setzen(
            tx,
            "A-000003",
            "pilgersdorf",
            &Lagerregel::ExternGenuegt,
            &admin(),
            &z,
        )
        .unwrap_err();
        assert!(e.contains("keine Lagerregel"), "{e}");
        assert!(lager::verfuegbarkeit(tx, "A-000003", &z).is_err());
    });
}
