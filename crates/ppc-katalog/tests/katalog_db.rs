// Co-author: OpenAI Codex
//! Database tests for catalog and prices (Migration 0007; IMP-01 to IMP-03, PRE-01, A-25, A-26,
//! O-94, quantity frame 1000 items × 10 price updates).
//!
//! Wie `ppc-db/tests/journal_db.rs`: need `PPC_TEST_DATABASE_URL` (Superuser), otherwise skipped;
//! with `PPC_DB_PFLICHT=1` Duty. Each test creates a fresh database.

#![allow(clippy::unwrap_used)]

use jiff::{SignedDuration, Timestamp};
use postgres::{Client, NoTls, Transaction};
use ppc_db::migration;
use ppc_db::protokoll::Bestaetigung;
use ppc_katalog::artikel::{Artikel, Gruppe, Hersteller};
use ppc_katalog::db::{self, Admin, Ergebnis, Lauf, Zeit};
use ppc_katalog::feed::Format;
use ppc_katalog::medien::{Art, Medium};
use ppc_preis::kalkulation::Rundung;
use ppc_preis::schutz::{Grund, Schwellen};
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

fn einlesen(d: &mut TestDb, lieferant: &str, daten: &[u8], z: &Zeit) -> Lauf {
    d.als("ppc_feed", |tx| {
        db::preisliste_einlesen(tx, lieferant, daten, z).unwrap()
    })
}

fn berechnen(d: &mut TestDb, nr: &str, z: &Zeit) -> Ergebnis {
    d.als("ppc_core", |tx| {
        db::preis_berechnen(tx, nr, &Schwellen::default(), z).unwrap()
    })
}

/// The camp rule "externally suffices" (Ch. 48 §3.1, Migration 0008), then actively.
fn aktivieren(tx: &mut Transaction<'_>, nr: &str, actor: &str, z: &Zeit) {
    tx.execute(
        "INSERT INTO lager.artikel_lagerregel (artikelnummer, lager_id, art, geaendert)
         VALUES ($1, 'pilgersdorf', 'extern_genuegt', now())",
        &[&nr],
    )
    .unwrap();
    db::status_setzen(tx, nr, "aktiv", actor, z).unwrap();
}

fn admin() -> Admin {
    Admin {
        name: "wolfgang".into(),
        bestaetigung: Bestaetigung::Passkey,
        it_ticket_id: Some("T-2027-0001".into()),
    }
}

fn anzahl(c: &mut Client, typ: &str) -> i64 {
    c.query_one(
        "SELECT count(*) FROM journal.ereignis WHERE event_type = $1",
        &[&typ],
    )
    .unwrap()
    .get(0)
}

#[test]
fn a25_a26_ablauf_mit_schutzregel() {
    let mut d = db!();
    stammdaten(&mut d);
    let z0 = zeit(0);
    d.als("ppc_core", |tx| {
        db::artikel_anlegen(
            tx,
            &artikel("A-000001", Some("4043619838691"), "21KS0012GE"),
            "wolfgang",
            &z0,
        )
        .unwrap();
        aktivieren(tx, "A-000001", "wolfgang", &z0);
    });

    // IMP-01: Run taken over, offers in staging.
    let l = einlesen(
        &mut d,
        "api",
        &liste(&[("D-1", "4043619838691", "1000,00", 5)]),
        &z0,
    );
    assert!(matches!(l, Lauf::Uebernommen { zeilen: 1, .. }), "{l:?}");
    // Allocation only suggested: does not count yet.
    let n = d.als("ppc_core", |tx| {
        db::zuordnungen_vorschlagen(tx, "api").unwrap()
    });
    assert_eq!(n, 1);
    assert_eq!(berechnen(&mut d, "A-000001", &z0), Ergebnis::KeineQuelle);
    d.als("ppc_core", |tx| {
        db::zuordnung_bestaetigen(tx, "api", "D-1", "A-000001", "wolfgang", &z0).unwrap();
    });

    // First prize: always proposal (no reference price). 1000 × 1.15 = 1150 net, 1380 gross.
    let Ergebnis::Vorgeschlagen {
        id,
        brutto,
        gruende,
    } = berechnen(&mut d, "A-000001", &z0)
    else {
        panic!()
    };
    assert_eq!(brutto, Cent(138_000));
    assert_eq!(gruende, vec![Grund::KeinReferenzpreis]);
    // Same run again: no second proposal.
    assert_eq!(
        berechnen(&mut d, "A-000001", &z0),
        Ergebnis::VorschlagBesteht { id }
    );
    // Release only with level 3.
    let ohne = Admin {
        bestaetigung: Bestaetigung::Keine,
        ..admin()
    };
    let e = d
        .client
        .transaction()
        .map(|mut tx| db::vorschlag_freigeben(&mut tx, id, &ohne, &z0))
        .unwrap();
    assert!(e.unwrap_err().contains("Stufe 3"));
    let v = d.als("ppc_core", |tx| {
        db::vorschlag_freigeben(tx, id, &admin(), &z0).unwrap()
    });
    assert_eq!(v, 1);

    // PRE-01: +4 % automatic, +4 % again (against reference +8.16) → Proposal.
    let z1 = zeit(1);
    einlesen(
        &mut d,
        "api",
        &liste(&[("D-1", "4043619838691", "1040,00", 5)]),
        &z1,
    );
    assert_eq!(
        berechnen(&mut d, "A-000001", &z1),
        Ergebnis::Veroeffentlicht {
            version: 2,
            brutto: Cent(143_520)
        }
    );
    let z2 = zeit(2);
    einlesen(
        &mut d,
        "api",
        &liste(&[("D-1", "4043619838691", "1081,60", 5)]),
        &z2,
    );
    let Ergebnis::Vorgeschlagen { gruende, .. } = berechnen(&mut d, "A-000001", &z2) else {
        panic!()
    };
    assert_eq!(gruende, vec![Grund::UeberSchwelle { abweichung_bp: 816 }]);

    // IMP-02: Jump +40 % → Suggestion, old price valid.
    let z3 = zeit(3);
    einlesen(
        &mut d,
        "api",
        &liste(&[("D-1", "4043619838691", "1456,00", 5)]),
        &z3,
    );
    let Ergebnis::Vorgeschlagen { gruende, .. } = berechnen(&mut d, "A-000001", &z3) else {
        panic!()
    };
    assert!(
        matches!(
            gruende[0],
            Grund::Preissprung {
                abweichung_bp: 4000
            }
        ),
        "{gruende:?}"
    );
    let p = d.als("ppc_core", |tx| {
        db::preis_lesen(tx, "A-000001", z3.jetzt).unwrap().unwrap()
    });
    assert_eq!(
        (p.version, p.brutto, p.bestellbar),
        (2, Cent(143_520), true)
    );
    // Only one open proposal per article; the outdated ones are "replaced".
    let offen: i64 = d
        .client
        .query_one(
            "SELECT count(*) FROM preis.vorschlag WHERE status = 'offen'",
            &[],
        )
        .unwrap()
        .get(0);
    assert_eq!(offen, 1);

    // Price again as published: unchanged, open proposal completed.
    let z4 = zeit(4);
    einlesen(
        &mut d,
        "api",
        &liste(&[("D-1", "4043619838691", "1040,00", 5)]),
        &z4,
    );
    assert_eq!(berechnen(&mut d, "A-000001", &z4), Ergebnis::Unveraendert);
    let offen: i64 = d
        .client
        .query_one(
            "SELECT count(*) FROM preis.vorschlag WHERE status = 'offen'",
            &[],
        )
        .unwrap()
        .get(0);
    assert_eq!(offen, 0);

    // § 9a PrAG: The lowest price of the last 30 days is the first prize.
    let p = d.als("ppc_core", |tx| {
        db::preis_lesen(tx, "A-000001", z4.jetzt).unwrap().unwrap()
    });
    assert_eq!(p.tiefstpreis_30_tage, Some(Cent(138_000)));

    // Journal: everything booked, chain and admin action with ticket.
    assert_eq!(anzahl(&mut d.client, "PREIS_VEROEFFENTLICHT"), 2);
    assert_eq!(anzahl(&mut d.client, "PREISLISTE_EINGELESEN"), 5);
    assert_eq!(anzahl(&mut d.client, "ADMIN_AKTION"), 1);
    let ticket: String = d
        .client
        .query_one("SELECT it_ticket_id FROM journal.admin_aktion", &[])
        .unwrap()
        .get(0);
    assert_eq!(ticket, "T-2027-0001");
    let kette = ppc_db::journal::lesen(&mut d.client, 1).unwrap();
    ppc_journal::kette::pruefen_ganz(&kette).unwrap();

    // Chapter 48 §2: An open point per proposal "Price release" (one per article); release takes
    // care of it, "unchanged" makes it obsolete.
    assert_eq!(anzahl(&mut d.client, "AUFGABE_ANGELEGT"), 2);
    assert_eq!(anzahl(&mut d.client, "AUFGABE_ABGESCHLOSSEN"), 2);
    let punkte: Vec<(String, String, String)> = d
        .client
        .query(
            "SELECT nummer, status, entscheidung FROM aufgabe.punkt WHERE typ = 'preisfreigabe' ORDER BY nummer",
            &[],
        )
        .unwrap()
        .iter()
        .map(|r| (r.get(0), r.get(1), r.get(2)))
        .collect();
    assert_eq!(
        punkte,
        vec![
            (
                "OP-2027-000001".into(),
                "erledigt".into(),
                "freigeben".into()
            ),
            ("OP-2027-000002".into(), "hinfaellig".into(), String::new()),
        ]
    );

    // Empty 0010 (admin access) and 0009 (stocks) go back first, then 0008 refuses to dismantle due
    // to the storage data.
    assert_eq!(migration::zuruecknehmen(&mut d.client).unwrap(), 25);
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
fn imp_fehlerhafter_lauf_wird_ganz_verworfen() {
    let mut d = db!();
    stammdaten(&mut d);
    let z = zeit(0);
    let gut = liste(&[
        ("D-1", "", "10,00", 5),
        ("D-2", "", "20,00", 5),
        ("D-3", "", "30,00", 5),
    ]);
    assert!(matches!(
        einlesen(&mut d, "api", &gut, &z),
        Lauf::Uebernommen { .. }
    ));
    // A negative bearing position: whole barrel discarded, old stand remains.
    let schlecht = liste(&[
        ("D-1", "", "99,00", 5),
        ("D-2", "", "20,00", -1),
        ("D-3", "", "30,00", 5),
    ]);
    let Lauf::Verworfen { gruende, .. } = einlesen(&mut d, "api", &schlecht, &zeit(1)) else {
        panic!()
    };
    assert!(gruende[0].contains("negativer Lagerstand"));
    let ek: i64 = d
        .client
        .query_one(
            "SELECT ek_netto_e4 FROM einkauf.angebot WHERE haendlernummer = 'D-1'",
            &[],
        )
        .unwrap()
        .get(0);
    assert_eq!(ek, 100_000);
    // File significantly smaller than usual (1 instead of 3 lines).
    let klein = liste(&[("D-1", "", "10,00", 5)]);
    assert!(matches!(
        einlesen(&mut d, "api", &klein, &zeit(2)),
        Lauf::Verworfen { .. }
    ));
    assert_eq!(anzahl(&mut d.client, "PREISLISTE_VERWORFEN"), 2);
    let verworfen: i64 = d
        .client
        .query_one(
            "SELECT count(*) FROM einkauf.lauf WHERE status = 'verworfen'",
            &[],
        )
        .unwrap()
        .get(0);
    assert_eq!(verworfen, 2);
}

#[test]
fn imp_03_veraltet_und_kategorie_vor_preis() {
    let mut d = db!();
    stammdaten(&mut d);
    let z = zeit(0);
    d.als("ppc_core", |tx| {
        db::artikel_anlegen(tx, &artikel("A-000001", None, "X1"), "w", &z).unwrap();
        aktivieren(tx, "A-000001", "w", &z);
    });
    // "Emergency is category "avoid" but cheaper: counts only without preferred.
    einlesen(&mut d, "api", &liste(&[("D-1", "", "100,00", 5)]), &z);
    einlesen(&mut d, "teuer", &liste(&[("T-1", "", "90,00", 5)]), &z);
    d.als("ppc_core", |tx| {
        db::zuordnung_bestaetigen(tx, "api", "D-1", "A-000001", "w", &z).unwrap();
        db::zuordnung_bestaetigen(tx, "teuer", "T-1", "A-000001", "w", &z).unwrap();
    });
    let Ergebnis::Vorgeschlagen { id, brutto, .. } = berechnen(&mut d, "A-000001", &z) else {
        panic!()
    };
    assert_eq!(brutto, Cent(13_800)); // aus 100,00 (api), nicht aus 90,00
    d.als("ppc_core", |tx| {
        db::vorschlag_freigeben(tx, id, &admin(), &z).unwrap()
    });

    // 3 h later without new run of api (interval 1 h): api outdated, the price now comes from
    // "adventure" (after new run there).
    let z3 = zeit(3);
    einlesen(&mut d, "teuer", &liste(&[("T-1", "", "90,00", 5)]), &z3);
    let e = berechnen(&mut d, "A-000001", &z3);
    assert!(matches!(e, Ergebnis::Vorgeschlagen { .. }), "{e:?}"); // −10 % gegen Referenz
    // Without current source: currently not available.
    let z9 = zeit(9);
    assert_eq!(berechnen(&mut d, "A-000001", &z9), Ergebnis::KeineQuelle);
    let p = d.als("ppc_core", |tx| {
        db::preis_lesen(tx, "A-000001", z9.jetzt).unwrap().unwrap()
    });
    assert!(!p.bestellbar);
    assert_eq!(p.sperrgrund, "keine_quelle");
    // New run: reordered.
    let z10 = zeit(10);
    einlesen(&mut d, "api", &liste(&[("D-1", "", "100,00", 5)]), &z10);
    berechnen(&mut d, "A-000001", &z10);
    let p = d.als("ppc_core", |tx| {
        db::preis_lesen(tx, "A-000001", z10.jetzt).unwrap().unwrap()
    });
    assert!(p.bestellbar);
}

#[test]
fn o_94_frist_und_mindestaufschlag() {
    let mut d = db!();
    stammdaten(&mut d);
    let z = zeit(0);
    d.als("ppc_core", |tx| {
        db::artikel_anlegen(tx, &artikel("A-000001", None, "X1"), "w", &z).unwrap();
        aktivieren(tx, "A-000001", "w", &z);
        db::lieferant_anlegen(tx, "dritter", "Dritter", 100, 60, Betrag(0), &format()).unwrap();
    });
    einlesen(&mut d, "api", &liste(&[("D-1", "", "100,00", 5)]), &z);
    d.als("ppc_core", |tx| {
        db::zuordnung_bestaetigen(tx, "api", "D-1", "A-000001", "w", &z).unwrap()
    });
    let Ergebnis::Vorgeschlagen { id, .. } = berechnen(&mut d, "A-000001", &z) else {
        panic!()
    };
    d.als("ppc_core", |tx| {
        db::vorschlag_freigeben(tx, id, &admin(), &z).unwrap()
    });
    // EK steigt auf 110: alter Preis 115 netto < 110 × 1,08 = 118,80.
    let z1 = zeit(1);
    einlesen(&mut d, "api", &liste(&[("D-1", "", "110,00", 5)]), &z1);
    let Ergebnis::Vorgeschlagen { id, .. } = berechnen(&mut d, "A-000001", &z1) else {
        panic!()
    };
    // Nothing happens before the deadline, after which the article is not available.
    assert!(
        d.als("ppc_core", |tx| db::fristen_pruefen(tx, &zeit(20)).unwrap())
            .is_empty()
    );
    let gesperrt = d.als("ppc_core", |tx| db::fristen_pruefen(tx, &zeit(26)).unwrap());
    assert_eq!(gesperrt, vec!["A-000001".to_string()]);
    assert_eq!(anzahl(&mut d.client, "BESTELLBARKEIT_GEAENDERT"), 1);
    // Release picks up the lock.
    d.als("ppc_core", |tx| {
        db::vorschlag_freigeben(tx, id, &admin(), &zeit(27)).unwrap()
    });
    let p = d.als("ppc_core", |tx| {
        db::preis_lesen(tx, "A-000001", zeit(27).jetzt)
            .unwrap()
            .unwrap()
    });
    assert!(p.bestellbar);
    assert_eq!(p.brutto, Cent(15_180));
}

#[test]
fn medien_grenzen_auch_in_der_datenbank() {
    let mut d = db!();
    stammdaten(&mut d);
    let z = zeit(0);
    let png = |w: u32| {
        let mut v = b"\x89PNG\r\n\x1a\n\x00\x00\x00\x0dIHDR".to_vec();
        v.extend_from_slice(&w.to_be_bytes());
        v.extend_from_slice(&600u32.to_be_bytes());
        v.extend_from_slice(&[8, 6, 0, 0, 0]);
        v
    };
    let mut glb = b"glTF".to_vec();
    glb.extend_from_slice(&2u32.to_le_bytes());
    glb.extend_from_slice(&12u32.to_le_bytes());
    let mut m: Vec<Medium> = (1..=10)
        .map(|p| Medium::aus_datei(Art::Bild, p, &png(400 + u32::from(p)), "Ansicht").unwrap())
        .collect();
    m.push(Medium::aus_datei(Art::Modell3d, 1, &glb, "3D-Ansicht").unwrap());
    d.als("ppc_core", |tx| {
        db::artikel_anlegen(tx, &artikel("A-000001", None, "X1"), "w", &z).unwrap();
        db::medien_setzen(tx, "A-000001", &m, "w", &z).unwrap();
    });
    let docs: i32 = d
        .client
        .query_one(
            "SELECT cardinality(doc_sha256) FROM journal.ereignis WHERE event_type = 'ARTIKEL_GEAENDERT'",
            &[],
        )
        .unwrap()
        .get(0);
    assert_eq!(docs, 11);
    // Directly in the database: Figure 11 and second 3D view fail.
    let mut tx = d.client.transaction().unwrap();
    tx.batch_execute("SET LOCAL ROLE ppc_core").unwrap();
    let e = tx.batch_execute(
        "INSERT INTO katalog.medium VALUES ('A-000001', 'bild', 11, sha256('x'), 'image/png', 1, 400, 400, 'x')",
    );
    assert!(e.is_err());
    drop(tx);
    let e = d.client.batch_execute(
        "INSERT INTO katalog.medium VALUES ('A-000001', 'modell_3d', 2, sha256('x'), 'model/gltf-binary', 1, NULL, NULL, 'x')",
    );
    assert!(e.is_err());
}

#[test]
fn rollen_trennen_feed_und_kern() {
    let mut d = db!();
    stammdaten(&mut d);
    let versuch = |c: &mut Client, rolle: &str, sql: &str| {
        let mut tx = c.transaction().unwrap();
        tx.batch_execute(&format!("SET LOCAL ROLE {rolle}"))
            .unwrap();
        tx.batch_execute(sql).is_ok()
    };
    // ppc_feed does not see any catalog or prices and cannot change suppliers.
    assert!(!versuch(
        &mut d.client,
        "ppc_feed",
        "SELECT * FROM katalog.artikel"
    ));
    assert!(!versuch(
        &mut d.client,
        "ppc_feed",
        "SELECT * FROM preis.aktuell"
    ));
    assert!(!versuch(
        &mut d.client,
        "ppc_feed",
        "UPDATE einkauf.lieferant SET gesperrt = true"
    ));
    assert!(!versuch(
        &mut d.client,
        "ppc_feed",
        "SELECT * FROM einkauf.zuordnung"
    ));
    // ppc_core does not write any staging and does not delete prices.
    assert!(!versuch(
        &mut d.client,
        "ppc_core",
        "UPDATE einkauf.angebot SET ek_netto_e4 = 1"
    ));
    assert!(!versuch(
        &mut d.client,
        "ppc_core",
        "DELETE FROM preis.verlauf"
    ));
    assert!(!versuch(
        &mut d.client,
        "ppc_core",
        "DELETE FROM preis.vorschlag"
    ));
    assert!(versuch(
        &mut d.client,
        "ppc_verify",
        "SELECT * FROM preis.verlauf"
    ));
}

/// Volume scaffolding: 1000 articles, 10 price updates per day with 1000 lines.
#[test]
fn mengengeruest_1000_artikel_10_updates() {
    let mut d = db!();
    stammdaten(&mut d);
    let z = zeit(0);
    let anfang = std::time::Instant::now();
    d.als("ppc_core", |tx| {
        for i in 1..=1000 {
            let nr = format!("A-{i:06}");
            db::artikel_anlegen(tx, &artikel(&nr, None, &format!("M{i}")), "w", &z).unwrap();
            aktivieren(tx, &nr, "w", &z);
        }
    });
    let liste_mit = |faktor: i64| {
        let mut s = KOPF.to_string();
        for i in 1..=1000i64 {
            // Basic price 100,00 + i; ±1% per barrel by the middle, rounded to cent.
            let ek = (10_000 + i * 100) * (1000 + faktor) / 1000;
            s.push_str(&format!(
                "D-{i};;M{i};Artikel {i};{},{:02};5;2\n",
                ek / 100,
                ek % 100
            ));
        }
        s.into_bytes()
    };
    einlesen(&mut d, "api", &liste_mit(0), &z);
    let n = d.als("ppc_core", |tx| {
        db::zuordnungen_vorschlagen(tx, "api").unwrap()
    });
    assert_eq!(n, 1000);
    d.client
        .batch_execute("UPDATE einkauf.zuordnung SET bestaetigt = true, bestaetigt_von = 'w', bestaetigt_am = now()")
        .unwrap();
    // Release first prices (one proposal each).
    let e = d.als("ppc_core", |tx| {
        db::preise_berechnen_lieferant(tx, "api", &Schwellen::default(), &z).unwrap()
    });
    assert_eq!(e.len(), 1000);
    d.als("ppc_core", |tx| {
        for (_, x) in &e {
            let Ergebnis::Vorgeschlagen { id, .. } = x else {
                panic!("{x:?}")
            };
            db::vorschlag_freigeben(tx, *id, &admin(), &z).unwrap();
        }
    });
    let vorbereitung = anfang.elapsed();
    let anfang = std::time::Instant::now();
    let mut veroeffentlicht = 0;
    for lauf in 1..=10i64 {
        let zl = Zeit {
            jetzt: z.jetzt + SignedDuration::from_mins(lauf * 50),
            datum: z.datum,
        };
        let faktor = if lauf % 2 == 0 { 10 } else { -10 };
        let l = einlesen(&mut d, "api", &liste_mit(faktor), &zl);
        assert!(matches!(l, Lauf::Uebernommen { zeilen: 1000, .. }));
        let e = d.als("ppc_core", |tx| {
            db::preise_berechnen_lieferant(tx, "api", &Schwellen::default(), &zl).unwrap()
        });
        veroeffentlicht += e
            .iter()
            .filter(|(_, x)| matches!(x, Ergebnis::Veroeffentlicht { .. }))
            .count();
    }
    let laeufe = anfang.elapsed();
    eprintln!("Mengengerüst: Vorbereitung {vorbereitung:?}, 10 Läufe × 1000 Artikel {laeufe:?}");
    assert_eq!(veroeffentlicht, 10_000);
    // Generous limit for slow CI computers; target are seconds.
    assert!(laeufe < std::time::Duration::from_secs(300), "{laeufe:?}");
    let kette = ppc_db::journal::lesen(&mut d.client, 1).unwrap();
    ppc_journal::kette::pruefen_ganz(&kette).unwrap();
}

/// KOM-01 und KOM-02 mit Merkmalen aus der Datenbank (Migration 0008).
#[test]
fn kom_01_kom_02_mit_datenbank() {
    use ppc_katalog::kompat;
    use ppc_kompat::{Ergebnis as K, Kategorie, Merkmale};
    let mut d = db!();
    stammdaten(&mut d);
    let z = zeit(0);
    let m = |v: serde_json::Value| -> Merkmale { serde_json::from_value(v).unwrap() };
    d.als("ppc_core", |tx| {
        for (nr, k, merkmale) in [
            ("A-000101", Kategorie::Mainboard, m(serde_json::json!({"sockel": "AM5",
                "speichertypen": ["DDR5"], "speicherbauform": "DIMM", "speicherslots": 4,
                "formfaktor": "ATX"}))),
            ("A-000102", Kategorie::Arbeitsspeicher, m(serde_json::json!({"speichertyp": "DDR4",
                "speicherbauform": "DIMM", "speichertakt": 3200, "module": 2, "kapazitaet_gb": 32}))),
            ("A-000103", Kategorie::Arbeitsspeicher, m(serde_json::json!({"speichertyp": "DDR5",
                "speicherbauform": "DIMM", "speichertakt": 5600, "module": 2, "kapazitaet_gb": 32}))),
            ("A-000104", Kategorie::Arbeitsspeicher, m(serde_json::json!({"speichertyp": "DDR5",
                "speicherbauform": "SO-DIMM", "speichertakt": 5600, "module": 1, "kapazitaet_gb": 16}))),
        ] {
            db::artikel_anlegen(tx, &artikel(nr, None, nr), "w", &z).unwrap();
            kompat::merkmale_setzen(tx, nr, k, &merkmale, "w", &z).unwrap();
            aktivieren(tx, nr, "w", &z);
        }
        // Template rejects nonsense before it is saved.
        let e = kompat::merkmale_setzen(
            tx,
            "A-000101",
            Kategorie::Mainboard,
            &m(serde_json::json!({"sockel": "AM5"})),
            "w",
            &z,
        )
        .unwrap_err();
        assert!(e.contains("Pflichtmerkmal"), "{e}");
    });
    // KOM-01: DDR4 zum DDR5-Mainboard → Warnung vor dem Warenkorb.
    let r = d.als("ppc_core", |tx| {
        kompat::pruefen(tx, &[("A-000101", 1), ("A-000102", 1)]).unwrap()
    });
    assert_eq!(r.ergebnis, K::PasstNicht);
    assert_eq!(r.warnungen()[0].regel, "speichertyp");
    // KOM-02: Zubehörvorschlag nur mit sicher passenden Teilen.
    let passend = d.als("ppc_core", |tx| {
        kompat::passende(tx, "A-000101", Kategorie::Arbeitsspeicher).unwrap()
    });
    assert_eq!(passend, vec!["A-000103".to_string()]);
    // Characteristics can be filtered via the GIN index (Ch. 05).
    let n: i64 = d
        .client
        .query_one(
            "SELECT count(*) FROM katalog.artikel WHERE merkmale @> '{\"speichertyp\": \"DDR5\"}'",
            &[],
        )
        .unwrap()
        .get(0);
    assert_eq!(n, 2);
    assert_eq!(anzahl(&mut d.client, "ARTIKEL_GEAENDERT"), 8);
}

// Co-author: OpenAI Codex. Same product, reference and GTIN, different supply keys.
#[test]
fn supplier_batch_key() {
    let mut d = db!();
    stammdaten(&mut d);
    let z = zeit(0);
    d.als("ppc_core", |tx| {
        for (sku, supplier, batch) in [
            ("A-000001", "api", None),
            ("A-000002", "api", Some("001")),
            ("A-000003", "teuer", None),
        ] {
            db::insert_sourced(
                tx,
                &artikel(sku, Some("4043619838691"), "X1"),
                "w",
                &z,
                Some(supplier),
                batch,
            )
            .unwrap();
        }
    });
    for batch in [None, Some("001")] {
        let mut tx = d.client.transaction().unwrap();
        assert!(
            db::insert_sourced(
                &mut tx,
                &artikel("A-000004", None, "X1"),
                "w",
                &z,
                Some("api"),
                batch
            )
            .is_err()
        );
        tx.rollback().unwrap();
    }
}

/// SD-04: the answer of CRADiPa becomes evidence. The same answer the next day stores nothing,
/// shortly before the end or with new rules it does.
#[test]
fn nachweis_aus_cradipa_uebernehmen() {
    use ppc_cradipa::antworten::{Ampel, Produktstand};
    use ppc_katalog::nachweis::{self, Lage};
    let mut d = db!();
    stammdaten(&mut d);
    let mut vektoren: serde_json::Value = serde_json::from_str(include_str!(
        "../../ppc-cradipa/tests/daten/cce-v0.1-vectors.json"
    ))
    .unwrap();
    let mut p: Produktstand = serde_json::from_value(serde_json::json!({
        "envelope": vektoren[0].take(),
        "policy_decision": {"engine_id": "cradipa", "policy_pack_version": "eu-core-2026.12",
                            "overall": "green", "findings": []},
    }))
    .unwrap();
    d.als("ppc_core", |tx| {
        let z = zeit(0);
        db::artikel_anlegen(
            tx,
            &artikel("A-000001", Some("4043619838691"), "83869"),
            "w",
            &z,
        )
        .unwrap();
        aktivieren(tx, "A-000001", "w", &z);
        assert_eq!(
            nachweis::zu_pruefen(tx).unwrap(),
            [("A-000001".to_string(), "4043619838691".to_string())]
        );
        // One point for all articles without evidence.
        assert_eq!(nachweis::lage_melden(tx, &z).unwrap(), 1);
        assert_eq!(ppc_aufgabe::offene(tx).unwrap().len(), 1);

        let mut nehmen =
            |p: &Produktstand, z: &Zeit| nachweis::uebernehmen(tx, "A-000001", "AT", p, z);
        assert!(nehmen(&p, &z).unwrap());
        assert!(!nehmen(&p, &zeit(24)).unwrap());
        assert!(nehmen(&p, &zeit(24 * 24)).unwrap());
        p.policy_decision.policy_pack_version = "eu-core-2027.01".into();
        p.policy_decision.overall = Ampel::Red;
        assert!(nehmen(&p, &zeit(25 * 24)).unwrap());
        p.envelope.product_identity.mpn = Some("anders".into());
        let e = nehmen(&p, &zeit(25 * 24)).unwrap_err();
        assert!(e.contains("anderen Produkt"), "{e}");

        let s = nachweis::stand(tx, "A-000001", "AT", zeit(26 * 24).jetzt).unwrap();
        assert_eq!(s.lage, Lage::Rot);
    });
    assert_eq!(anzahl(&mut d.client, "COMPLIANCE_GEPRUEFT"), 3);
}
