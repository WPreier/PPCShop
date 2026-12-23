//! Migration.
//!
//! Rules (ShopPlan chapter 36 "expand, then clean up"):
//! * An extradition of migration will never be changed. The race compares the
//!   SHA-256 each file with the log and cancels if it is different.
//! * Each migration has a reverse script (`NNNN_name.zurueck.sql`).
//! * Each migration is carried out in a separate transaction with
//!   `SET LOCAL ppc.migration = 'aktiv'`; only then allow the event trigger DDL on the schemas
//!   `journal` and `schutz`.

use postgres::{Client, Transaction};
use sha2::{Digest, Sha256};

/// A migration with forward and reverse script.
#[derive(Debug, Clone, Copy)]
pub struct Migration {
    pub nummer: i32,
    pub name: &'static str,
    pub vorwaerts: &'static str,
    pub zurueck: &'static str,
}

impl Migration {
    pub fn pruefsumme(&self) -> Vec<u8> {
        Sha256::digest(self.vorwaerts.as_bytes()).to_vec()
    }
}

/// All migrations in sequence.
pub const MIGRATIONEN: &[Migration] = &[
    Migration {
        nummer: 1,
        name: "journal",
        vorwaerts: include_str!("../../../migrationen/0001_journal.sql"),
        zurueck: include_str!("../../../migrationen/0001_journal.zurueck.sql"),
    },
    Migration {
        nummer: 2,
        name: "siegel_nummernkreise",
        vorwaerts: include_str!("../../../migrationen/0002_siegel_nummernkreise.sql"),
        zurueck: include_str!("../../../migrationen/0002_siegel_nummernkreise.zurueck.sql"),
    },
    Migration {
        nummer: 3,
        name: "export_admin_aktion",
        vorwaerts: include_str!("../../../migrationen/0003_export_admin_aktion.sql"),
        zurueck: include_str!("../../../migrationen/0003_export_admin_aktion.zurueck.sql"),
    },
    Migration {
        nummer: 4,
        name: "belegnummer_zahlungsreferenz",
        vorwaerts: include_str!("../../../migrationen/0004_belegnummer_zahlungsreferenz.sql"),
        zurueck: include_str!("../../../migrationen/0004_belegnummer_zahlungsreferenz.zurueck.sql"),
    },
    Migration {
        nummer: 5,
        name: "zeitstempel",
        vorwaerts: include_str!("../../../migrationen/0005_zeitstempel.sql"),
        zurueck: include_str!("../../../migrationen/0005_zeitstempel.zurueck.sql"),
    },
    Migration {
        nummer: 6,
        name: "compliance_typen",
        vorwaerts: include_str!("../../../migrationen/0006_compliance_typen.sql"),
        zurueck: include_str!("../../../migrationen/0006_compliance_typen.zurueck.sql"),
    },
    Migration {
        nummer: 7,
        name: "katalog_preis",
        vorwaerts: include_str!("../../../migrationen/0007_katalog_preis.sql"),
        zurueck: include_str!("../../../migrationen/0007_katalog_preis.zurueck.sql"),
    },
    Migration {
        nummer: 8,
        name: "lager_kompat_aufgaben",
        vorwaerts: include_str!("../../../migrationen/0008_lager_kompat_aufgaben.sql"),
        zurueck: include_str!("../../../migrationen/0008_lager_kompat_aufgaben.zurueck.sql"),
    },
    Migration {
        nummer: 9,
        name: "belege",
        vorwaerts: include_str!("../../../migrationen/0009_belege.sql"),
        zurueck: include_str!("../../../migrationen/0009_belege.zurueck.sql"),
    },
    Migration {
        nummer: 10,
        name: "admin_zugang",
        vorwaerts: include_str!("../../../migrationen/0010_admin_zugang.sql"),
        zurueck: include_str!("../../../migrationen/0010_admin_zugang.zurueck.sql"),
    },
    // Co-author: OpenAI Codex
    Migration {
        nummer: 11,
        name: "console",
        vorwaerts: include_str!("../../../migrationen/0011_console.sql"),
        zurueck: include_str!("../../../migrationen/0011_console.zurueck.sql"),
    },
    Migration {
        nummer: 12,
        name: "outbox",
        vorwaerts: include_str!("../../../migrationen/0012_outbox.sql"),
        zurueck: include_str!("../../../migrationen/0012_outbox.zurueck.sql"),
    },
    Migration {
        nummer: 13,
        name: "mail",
        vorwaerts: include_str!("../../../migrationen/0013_mail.sql"),
        zurueck: include_str!("../../../migrationen/0013_mail.zurueck.sql"),
    },
    Migration {
        nummer: 14,
        name: "preview",
        vorwaerts: include_str!("../../../migrationen/0014_preview.sql"),
        zurueck: include_str!("../../../migrationen/0014_preview.zurueck.sql"),
    },
    Migration {
        nummer: 15,
        name: "templates",
        vorwaerts: include_str!("../../../migrationen/0015_templates.sql"),
        zurueck: include_str!("../../../migrationen/0015_templates.zurueck.sql"),
    },
    Migration {
        nummer: 16,
        name: "showcase",
        vorwaerts: include_str!("../../../migrationen/0016_showcase.sql"),
        zurueck: include_str!("../../../migrationen/0016_showcase.zurueck.sql"),
    },
    Migration {
        nummer: 17,
        name: "register",
        vorwaerts: include_str!("../../../migrationen/0017_register.sql"),
        zurueck: include_str!("../../../migrationen/0017_register.zurueck.sql"),
    },
    Migration {
        nummer: 18,
        name: "sources",
        vorwaerts: include_str!("../../../migrationen/0018_sources.sql"),
        zurueck: include_str!("../../../migrationen/0018_sources.zurueck.sql"),
    },
    Migration {
        nummer: 19,
        name: "customers",
        vorwaerts: include_str!("../../../migrationen/0019_customers.sql"),
        zurueck: include_str!("../../../migrationen/0019_customers.zurueck.sql"),
    },
    Migration {
        nummer: 20,
        name: "direct",
        vorwaerts: include_str!("../../../migrationen/0020_direct.sql"),
        zurueck: include_str!("../../../migrationen/0020_direct.zurueck.sql"),
    },
    Migration {
        nummer: 21,
        name: "portal",
        vorwaerts: include_str!("../../../migrationen/0021_portal.sql"),
        zurueck: include_str!("../../../migrationen/0021_portal.zurueck.sql"),
    },
    Migration {
        nummer: 22,
        name: "checkout",
        vorwaerts: include_str!("../../../migrationen/0022_checkout.sql"),
        zurueck: include_str!("../../../migrationen/0022_checkout.zurueck.sql"),
    },
    Migration {
        nummer: 23,
        name: "kunden_auftraege",
        vorwaerts: include_str!("../../../migrationen/0023_kunden_auftraege.sql"),
        zurueck: include_str!("../../../migrationen/0023_kunden_auftraege.zurueck.sql"),
    },
    Migration {
        nummer: 24,
        name: "tickets",
        vorwaerts: include_str!("../../../migrationen/0024_tickets.sql"),
        zurueck: include_str!("../../../migrationen/0024_tickets.zurueck.sql"),
    },
    Migration {
        nummer: 25,
        name: "nachweis_grenzen",
        vorwaerts: include_str!("../../../migrationen/0025_nachweis_grenzen.sql"),
        zurueck: include_str!("../../../migrationen/0025_nachweis_grenzen.zurueck.sql"),
    },
];

/// Key of Advisory Block for Migrations ('PPCM').
const SPERRE: i64 = 0x5050_434D;

#[derive(Debug)]
pub enum MigrationsFehler {
    Datenbank(postgres::Error),
    /// An applied migration was subsequently changed.
    Veraendert {
        nummer: i32,
        name: String,
    },
    /// In the database is a migration that this program does not know (the latest version was
    /// already running). Relapse is allowed because migrations only expand; it is reported anyway.
    Unbekannt(i32),
    NichtsZurueckzunehmen,
}

impl std::fmt::Display for MigrationsFehler {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Datenbank(e) => match e.as_db_error() {
                Some(d) => write!(f, "Datenbank: {}", d.message()),
                None => write!(f, "Datenbank: {e}"),
            },
            Self::Veraendert { nummer, name } => {
                write!(
                    f,
                    "Migration {nummer:04} {name} wurde nach dem Anwenden verändert"
                )
            }
            Self::Unbekannt(n) => write!(
                f,
                "Migration {n:04} ist in der Datenbank, aber nicht in diesem Programm"
            ),
            Self::NichtsZurueckzunehmen => write!(f, "keine Migration zum Zurücknehmen"),
        }
    }
}

impl std::error::Error for MigrationsFehler {}

impl From<postgres::Error> for MigrationsFehler {
    fn from(e: postgres::Error) -> Self {
        Self::Datenbank(e)
    }
}

/// Result of a run.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Lauf {
    pub angewendet: Vec<i32>,
    pub schon_da: Vec<i32>,
    /// Migration of a newer version of the program (only hint, no error).
    pub neuere: Vec<i32>,
}

fn protokoll_anlegen(c: &mut Client) -> Result<(), postgres::Error> {
    c.batch_execute(
        "CREATE SCHEMA IF NOT EXISTS migration;
         CREATE TABLE IF NOT EXISTS migration.protokoll (
             nummer        integer     PRIMARY KEY,
             name          text        NOT NULL,
             sha256        bytea       NOT NULL,
             angewendet_am timestamptz NOT NULL DEFAULT now(),
             angewendet_von text       NOT NULL DEFAULT current_user
         );",
    )
}

/// Apply all missing migrations.
pub fn migrieren(c: &mut Client) -> Result<Lauf, MigrationsFehler> {
    migrieren_mit(c, MIGRATIONEN)
}

pub fn migrieren_mit(c: &mut Client, liste: &[Migration]) -> Result<Lauf, MigrationsFehler> {
    protokoll_anlegen(c)?;
    let mut lauf = Lauf::default();
    let mut tx = c.transaction()?;
    tx.execute("SELECT pg_advisory_xact_lock($1)", &[&SPERRE])?;
    let vorhanden: Vec<(i32, String, Vec<u8>)> = tx
        .query(
            "SELECT nummer, name, sha256 FROM migration.protokoll ORDER BY nummer",
            &[],
        )?
        .iter()
        .map(|r| (r.get(0), r.get(1), r.get(2)))
        .collect();
    for (nummer, name, summe) in &vorhanden {
        match liste.iter().find(|m| m.nummer == *nummer) {
            Some(m) if m.pruefsumme() != *summe => {
                return Err(MigrationsFehler::Veraendert {
                    nummer: *nummer,
                    name: name.clone(),
                });
            }
            Some(_) => lauf.schon_da.push(*nummer),
            None => lauf.neuere.push(*nummer),
        }
    }
    for m in liste {
        if vorhanden.iter().any(|(n, _, _)| *n == m.nummer) {
            continue;
        }
        einzeln(&mut tx, m)?;
        lauf.angewendet.push(m.nummer);
    }
    tx.commit()?;
    Ok(lauf)
}

fn einzeln(tx: &mut Transaction<'_>, m: &Migration) -> Result<(), postgres::Error> {
    let mut sp = tx.transaction()?;
    sp.batch_execute("SET LOCAL ppc.migration = 'aktiv'")?;
    sp.batch_execute(m.vorwaerts)?;
    sp.execute(
        "INSERT INTO migration.protokoll (nummer, name, sha256) VALUES ($1, $2, $3)",
        &[&m.nummer, &m.name, &m.pruefsumme()],
    )?;
    sp.batch_execute("SET LOCAL ppc.migration = ''")?;
    sp.commit()
}

/// Returns the last migration applied with its reverse script.
pub fn zuruecknehmen(c: &mut Client) -> Result<i32, MigrationsFehler> {
    zuruecknehmen_mit(c, MIGRATIONEN)
}

pub fn zuruecknehmen_mit(c: &mut Client, liste: &[Migration]) -> Result<i32, MigrationsFehler> {
    protokoll_anlegen(c)?;
    let mut tx = c.transaction()?;
    tx.execute("SELECT pg_advisory_xact_lock($1)", &[&SPERRE])?;
    let letzte: Option<i32> = tx
        .query_opt("SELECT max(nummer) FROM migration.protokoll", &[])?
        .and_then(|r| r.get(0));
    let nummer = letzte.ok_or(MigrationsFehler::NichtsZurueckzunehmen)?;
    let m = liste
        .iter()
        .find(|m| m.nummer == nummer)
        .ok_or(MigrationsFehler::Unbekannt(nummer))?;
    tx.batch_execute("SET LOCAL ppc.migration = 'aktiv'")?;
    tx.batch_execute(m.zurueck)?;
    tx.execute(
        "DELETE FROM migration.protokoll WHERE nummer = $1",
        &[&nummer],
    )?;
    tx.commit()?;
    Ok(nummer)
}
