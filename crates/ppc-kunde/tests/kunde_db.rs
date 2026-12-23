//! Database tests for customers (migration 0023; chapters 20, 35 SV-05, 39; VK-27, VK-28, KON-06,
//! KON-12, DSG-01, DSG-07). Deletion with orders is tested in `ppc-auftrag/tests/auftrag_db.rs`.
//!
//! Need `PPC_TEST_DATABASE_URL` (superuser), otherwise skipped; mandatory with `PPC_DB_PFLICHT=1`.

#![allow(clippy::unwrap_used)]

use jiff::Timestamp;
use postgres::{Client, NoTls, Transaction};
use ppc_db::migration;
use ppc_db::protokoll::Bestaetigung;
use ppc_katalog::db::{Admin, Zeit};
use ppc_kunde::{
    self as kunde, Adressart, Adresse, Akteur, Angelegt, Geltung, Kondition, Kundenart, Loeschung,
    NeuerKunde, Regel, Rolle, Sperrgrund, Weg,
};
use ppc_preis::{Bp, Cent};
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

fn zeit() -> Zeit {
    let jetzt: Timestamp = "2027-02-01T08:00:00Z".parse().unwrap();
    Zeit {
        jetzt,
        datum: jiff::civil::date(2027, 2, 1),
    }
}

fn admin(bestaetigung: Bestaetigung) -> Admin {
    Admin {
        name: "wolfgang".into(),
        bestaetigung,
        it_ticket_id: None,
    }
}

fn adresse(art: Adressart, name: &str) -> Adresse {
    Adresse {
        art,
        name: name.into(),
        zusatz: String::new(),
        strasse: "Teststraße 1".into(),
        plz: "1010".into(),
        ort: "Wien".into(),
        land: "AT".into(),
    }
}

fn neu(art: Kundenart, uid: Option<&str>) -> NeuerKunde {
    NeuerKunde {
        art,
        direktkunde: true,
        name: "Musterbetrieb Geheim".into(),
        uid: uid.map(Into::into),
        inhaber_name: "Ina Inhaberin".into(),
        inhaber_email: "ina@example.test".into(),
        rechnungsadresse: adresse(Adressart::Rechnung, "Musterbetrieb Geheim"),
    }
}

fn anlegen(d: &mut TestDb, art: Kundenart, uid: Option<&str>) -> Angelegt {
    d.als("ppc_core", |tx| {
        kunde::anlegen(tx, &neu(art, uid), &admin(Bestaetigung::Keine), &zeit()).unwrap()
    })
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

fn ereignisse(d: &mut TestDb, nr: &str) -> Vec<String> {
    d.client
        .query(
            "SELECT event_type FROM journal.ereignis
              WHERE geschaefts_ref = $1 AND event_type <> 'ADMIN_AKTION' ORDER BY seq",
            &[&kunde::bezug(nr)],
        )
        .unwrap()
        .iter()
        .map(|r| r.get(0))
        .collect()
}

/// KON-12, DSG-07: account, confirmation, terms, lock; and no personal data in the journal.
#[test]
fn kon_12_konto_regel_sperre() {
    let mut d = db!();
    let z = zeit();
    let a2 = admin(Bestaetigung::Keine);
    let a3 = admin(Bestaetigung::Passkey);
    let k = anlegen(&mut d, Kundenart::Firma, Some("ATU12345678"));
    let nr = k.kundennummer.as_str();
    assert_eq!(nr, "k-10001");

    // One UID, one customer.
    let e = fehler(&mut d, |tx| {
        kunde::anlegen(tx, &neu(Kundenart::Firma, Some("ATU12345678")), &a2, &z)
    });
    assert_eq!(e, "Diese UID hat schon ein anderer Kunde");
    // A private person has none.
    fehler(&mut d, |tx| {
        kunde::anlegen(tx, &neu(Kundenart::Privat, Some("ATU87654321")), &a2, &z)
    });

    let konto = d.als("ppc_core", |tx| kunde::konto_sperren(tx, nr).unwrap());
    assert!(!konto.bestaetigt);
    assert_eq!(konto.regel, Regel::default());
    assert_eq!(konto.regel.bestellgrenze, Cent(100_000));

    let regel = Regel {
        rechnungskauf: true,
        bestellgrenze: Cent(250_000),
        ..Regel::default()
    };
    // Terms need level 3 with passkey.
    fehler(&mut d, |tx| {
        kunde::regel_setzen(tx, nr, &regel, "Direktkunde", &a2, &z)
    });
    let e = fehler(&mut d, |tx| {
        let r = Regel {
            sofortannahme: true,
            ..Regel::default()
        };
        kunde::regel_setzen(tx, nr, &r, "Direktkunde", &a3, &z)
    });
    assert_eq!(e, "Sofortannahme braucht den Rechnungskauf");

    d.als("ppc_core", |tx| {
        kunde::bestaetigen(tx, nr, Weg::Admin, &a2, &z).unwrap();
        kunde::regel_setzen(tx, nr, &regel, "Direktkunde", &a3, &z).unwrap();
        // Unchanged terms book nothing.
        kunde::regel_setzen(tx, nr, &regel, "Direktkunde", &a3, &z).unwrap();
        kunde::kondition_setzen(
            tx,
            nr,
            Geltung::Alles,
            Some(Kondition::Rabatt(Bp(500))),
            "Rahmenvertrag",
            &a3,
            &z,
        )
        .unwrap();
        // The dunning run locks without an admin, PPC unlocks.
        kunde::sperren(tx, nr, Sperrgrund::Zahlungsverzug, None, &z).unwrap();
        assert_eq!(
            kunde::konto_sperren(tx, nr).unwrap().gesperrt,
            Some(Sperrgrund::Zahlungsverzug)
        );
        assert!(kunde::sperren(tx, nr, Sperrgrund::Pruefung, Some(&a2), &z).is_err());
        kunde::entsperren(tx, nr, Some(&a2), &z).unwrap();
        assert!(kunde::entsperren(tx, nr, Some(&a2), &z).is_err());
    });
    assert_eq!(
        ereignisse(&mut d, nr),
        [
            "KUNDE_ANGELEGT",
            "KONTO_BESTAETIGT",
            "KUNDENREGEL_GEAENDERT",
            "KUNDENREGEL_GEAENDERT",
            "KUNDE_GESPERRT",
            "KUNDE_ENTSPERRT"
        ]
    );
    journal_ohne_personen(&mut d);
}

/// DSG-07: neither name nor address nor mail in any event.
fn journal_ohne_personen(d: &mut TestDb) {
    for r in d
        .client
        .query(
            "SELECT event_type, convert_from(payload_kanon, 'UTF8') || actor || geschaefts_ref
               FROM journal.ereignis",
            &[],
        )
        .unwrap()
    {
        let (typ, text): (String, String) = (r.get(0), r.get(1));
        for wort in ["Geheim", "Ina", "Teststraße", "example.test", "ATU"] {
            assert!(!text.contains(wort), "{typ} enthält {wort}: {text}");
        }
    }
}

/// VK-27, VK-28: users, roles and approval right. KON-06: nothing from another customer.
#[test]
fn vk_28_firmenbenutzer_freigaberecht() {
    let mut d = db!();
    let z = zeit();
    let ppc = admin(Bestaetigung::Keine);
    let k = anlegen(&mut d, Kundenart::Firma, None);
    let fremd = anlegen(&mut d, Kundenart::Firma, None);
    let nr = k.kundennummer.as_str();
    let inhaber = Akteur::Benutzer(k.inhaber);

    let (adm, leser, besteller) = d.als("ppc_core", |tx| {
        let mut b = |name: &str, rolle| {
            kunde::benutzer_anlegen(
                tx,
                nr,
                name,
                &format!("{name}@example.test"),
                rolle,
                None,
                &inhaber,
                &z,
            )
            .unwrap()
        };
        (
            b("adm", Rolle::Admin),
            b("leser", Rolle::Leser),
            b("besteller", Rolle::Besteller),
        )
    });
    // Same mail address (in other letters), second owner, somebody without the right.
    let e = fehler(&mut d, |tx| {
        kunde::benutzer_anlegen(
            tx,
            nr,
            "x",
            "ADM@example.test",
            Rolle::Leser,
            None,
            &inhaber,
            &z,
        )
    });
    assert_eq!(e, "Diese E-Mail-Adresse gibt es im Konto schon");
    let e = fehler(&mut d, |tx| {
        kunde::benutzer_anlegen(
            tx,
            nr,
            "x",
            "x@example.test",
            Rolle::Inhaber,
            None,
            &inhaber,
            &z,
        )
    });
    assert_eq!(e, "Das Konto hat schon einen Inhaber");
    for wer in [besteller, leser, fremd.inhaber] {
        let e = fehler(&mut d, |tx| {
            kunde::budget_setzen(tx, nr, None, Some(Cent(1)), &Akteur::Benutzer(wer))
        });
        assert_eq!(e, "keine Berechtigung");
    }

    // Only the owner or PPC gives the approval right, and never to a reader.
    let e = fehler(&mut d, |tx| {
        kunde::freigaberecht_setzen(tx, nr, besteller, true, &Akteur::Benutzer(adm), &z)
    });
    assert_eq!(e, "keine Berechtigung");
    let e = fehler(&mut d, |tx| {
        kunde::freigaberecht_setzen(tx, nr, leser, true, &inhaber, &z)
    });
    assert_eq!(e, "Ein Leser kann kein Freigaberecht haben");
    // The database refuses it as well.
    assert!(
        d.client
            .execute(
                "UPDATE kunde.benutzer SET freigaberecht = true, freigabe_seit = now(),
                        freigabe_von = 'x' WHERE id = $1",
                &[&leser],
            )
            .is_err()
    );
    d.als("ppc_core", |tx| {
        kunde::freigaberecht_setzen(tx, nr, besteller, true, &inhaber, &z).unwrap();
        kunde::freigaberecht_setzen(tx, nr, besteller, false, &Akteur::Ppc(&ppc), &z).unwrap();
        kunde::benutzer_deaktivieren(tx, nr, adm, &inhaber).unwrap();
        assert!(kunde::benutzer_deaktivieren(tx, nr, k.inhaber, &inhaber).is_err());
        let alle = kunde::benutzer(tx, nr).unwrap();
        let frei: Vec<Uuid> = alle
            .iter()
            .filter(|b| b.darf_freigeben())
            .map(|b| b.id)
            .collect();
        assert_eq!(frei, [k.inhaber]);
        // Address of another customer.
        assert_eq!(
            kunde::adresse(tx, nr, fremd.rechnungsadresse).unwrap_err(),
            "Adresse unbekannt"
        );
    });
    assert_eq!(
        ereignisse(&mut d, nr),
        [
            "KUNDE_ANGELEGT",
            "FREIGABERECHT_GEAENDERT",
            "FREIGABERECHT_GEAENDERT"
        ]
    );
    journal_ohne_personen(&mut d);

    // A private account has no further users.
    let p = anlegen(&mut d, Kundenart::Privat, None);
    let e = fehler(&mut d, |tx| {
        kunde::benutzer_anlegen(
            tx,
            &p.kundennummer,
            "x",
            "x@example.test",
            Rolle::Leser,
            None,
            &Akteur::Benutzer(p.inhaber),
            &z,
        )
    });
    assert_eq!(e, "Weitere Benutzer gibt es nur im Firmenkonto");
}

/// DSG-01 without orders: nothing personal remains, only the deletion register.
#[test]
fn dsg_01_loeschen_ohne_bestellung() {
    let mut d = db!();
    let z = zeit();
    let k = anlegen(&mut d, Kundenart::Privat, None);
    let nr = k.kundennummer.as_str();
    let l = d.als("ppc_core", |tx| {
        kunde::adresse_anlegen(
            tx,
            nr,
            &adresse(Adressart::Lieferung, "Ina Inhaberin"),
            &Akteur::Benutzer(k.inhaber),
        )
        .unwrap();
        kunde::loeschen(tx, nr, [7; 32], None, &z).unwrap()
    });
    let Loeschung::Erledigt(b) = l else {
        panic!("{l:?}")
    };
    assert_eq!((b.benutzer, b.adressen, b.gesperrt_bis), (1, 2, None));
    let r = d
        .client
        .query_one(
            "SELECT (SELECT count(*) FROM kunde.konto) + (SELECT count(*) FROM kunde.benutzer)
                  + (SELECT count(*) FROM kunde.adresse) + (SELECT count(*) FROM kunde_gesperrt.zuordnung),
                    (SELECT count(*) FROM kunde.loeschregister)",
            &[],
        )
        .unwrap();
    assert_eq!((r.get::<_, i64>(0), r.get::<_, i64>(1)), (0, 1));
    assert_eq!(
        ereignisse(&mut d, nr),
        ["KUNDE_ANGELEGT", "KUNDE_GELOESCHT"]
    );
    journal_ohne_personen(&mut d);
    // The number is never given out again.
    assert_eq!(
        anlegen(&mut d, Kundenart::Privat, None).kundennummer,
        "k-10002"
    );
}

/// DSG-07: every table of the new schemas names its data class and retention period.
#[test]
fn dsg_07_datenklasse_je_tabelle() {
    let mut d = db!();
    let ohne: Vec<String> = d
        .client
        .query(
            "SELECT c.oid::regclass::text FROM pg_class c
              WHERE c.relkind = 'r'
                AND (c.relnamespace::regnamespace::text IN ('kunde', 'kunde_gesperrt', 'auftrag')
                     OR c.oid = 'preis.kundenkondition'::regclass)
                AND coalesce(obj_description(c.oid), '') !~ '^Datenklasse [ABC]; Frist: .+'",
            &[],
        )
        .unwrap()
        .iter()
        .map(|r| r.get(0))
        .collect();
    assert!(ohne.is_empty(), "ohne Datenklasse: {ohne:?}");
}
