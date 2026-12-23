//! Throw-away database per test, as in the other database tests.
#![allow(clippy::unwrap_used, dead_code, missing_debug_implementations)]

use jiff::{SignedDuration, Timestamp};
use ppc_aufgabe::{self as aufgabe, Abschluss, Meldung, Prioritaet, Typ};
use ppc_db::migration;
use ppc_db::postgres::{Client, Config, NoTls};
use serde_json::json;
use uuid::Uuid;

pub struct TestDb {
    admin_url: String,
    pub cfg: Config,
    pub c: Client,
}

impl TestDb {
    pub fn neu() -> Option<Self> {
        let Ok(url) = std::env::var("PPC_TEST_DATABASE_URL") else {
            assert!(
                std::env::var("PPC_DB_PFLICHT").is_err(),
                "PPC_DB_PFLICHT gesetzt, aber PPC_TEST_DATABASE_URL fehlt"
            );
            eprintln!("übersprungen: PPC_TEST_DATABASE_URL nicht gesetzt");
            return None;
        };
        let name = format!("ppc_test_{}", Uuid::new_v4().simple());
        Client::connect(&url, NoTls)
            .unwrap()
            .batch_execute(&format!("CREATE DATABASE {name}"))
            .unwrap();
        let mut cfg: Config = url.parse().unwrap();
        cfg.dbname(&name);
        let mut c = cfg.connect(NoTls).unwrap();
        migration::migrieren(&mut c).unwrap();
        // The whole test runs with the rights of the programs.
        c.batch_execute("SET ROLE ppc_core").unwrap();
        Some(Self {
            admin_url: url,
            cfg,
            c,
        })
    }

    pub fn melden(&mut self, bezug: &str, prio: Prioritaet, t: Timestamp) -> String {
        let mut tx = self.c.transaction().unwrap();
        let g = aufgabe::melden(
            &mut tx,
            &Meldung {
                typ: Typ::LieferantAbgelehnt,
                bezug: bezug.into(),
                satz: format!("Lieferant lehnt {bezug} ab"),
                frist: Some("2041-02-03T16:00:00Z".parse().unwrap()),
                prioritaet: prio,
                daten: json!({}),
            },
            t,
            t.in_tz("UTC").unwrap().date(),
        )
        .unwrap();
        tx.commit().unwrap();
        g.nummer().to_string()
    }

    pub fn erledigen(&mut self, nummer: &str, t: Timestamp) {
        let mut tx = self.c.transaction().unwrap();
        aufgabe::abschliessen(
            &mut tx,
            nummer,
            &Abschluss::Erledigt {
                entscheidung: "ersatz_bestaetigen".into(),
                admin: "wolfgang".into(),
                admin_event: None,
            },
            t,
            t.in_tz("UTC").unwrap().date(),
        )
        .unwrap();
        tx.commit().unwrap();
    }

    pub fn text(&mut self, sql: &str) -> String {
        self.c
            .query_one(&format!("SELECT ({sql})::text"), &[])
            .unwrap()
            .get::<_, Option<String>>(0)
            .unwrap_or_default()
    }

    /// Queue state of a point and all its tickets: `angelegt [OP-…=offen]`.
    pub fn lage(&mut self, nummer: &str) -> String {
        self.text(&format!(
            "SELECT p.ticket_status || ' [' || coalesce(string_agg(t.shop_ref || '=' || t.status, ' '
                    ORDER BY t.generation), '') || ']'
               FROM aufgabe.punkt p LEFT JOIN aufgabe.ticket t ON t.punkt = p.nummer
              WHERE p.nummer = '{nummer}' GROUP BY p.ticket_status"
        ))
    }
}

impl Drop for TestDb {
    fn drop(&mut self) {
        if let Ok(mut a) = Client::connect(&self.admin_url, NoTls) {
            let name = self.cfg.get_dbname().unwrap_or_default();
            let _ = a.batch_execute(&format!("DROP DATABASE IF EXISTS {name} WITH (FORCE)"));
        }
    }
}

/// Start in the given year: the numbers of the points contain it, so that tests sharing one
/// simulator do not collide.
pub fn start(jahr: i16) -> Timestamp {
    format!("{jahr}-02-01T08:00:00Z").parse().unwrap()
}

pub fn minuten(n: i64) -> SignedDuration {
    SignedDuration::from_mins(n)
}
