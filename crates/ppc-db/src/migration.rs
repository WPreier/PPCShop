//! Migrationslauf.
//!
//! Regeln (ShopPlan Kap. 36 "erweitern, dann aufräumen"):
//! * Eine ausgelieferte Migration wird nie geändert. Der Lauf vergleicht die
//!   SHA-256 jeder Datei mit dem Protokoll und bricht bei Abweichung ab.
//! * Jede Migration hat ein Rückwärtsskript (`NNNN_name.zurueck.sql`).
//! * Jede Migration läuft in einer eigenen Transaktion mit
//!   `SET LOCAL ppc.migration = 'aktiv'`; nur dann erlauben die Event-Trigger
//!   DDL auf den Schemas `journal` und `schutz`.

use postgres::{Client, Transaction};
use sha2::{Digest, Sha256};

/// Eine Migration mit Vorwärts- und Rückwärtsskript.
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

/// Alle Migrationen in Reihenfolge.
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
];

/// Schlüssel der Advisory-Sperre für Migrationen ('PPCM').
const SPERRE: i64 = 0x5050_434D;

#[derive(Debug)]
pub enum MigrationsFehler {
    Datenbank(postgres::Error),
    /// Eine angewendete Migration wurde nachträglich verändert.
    Veraendert {
        nummer: i32,
        name: String,
    },
    /// In der Datenbank ist eine Migration, die dieses Programm nicht kennt
    /// (neuere Version lief schon). Rückfall bleibt erlaubt, weil Migrationen nur
    /// erweitern; gemeldet wird es trotzdem.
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

/// Ergebnis eines Laufs.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Lauf {
    pub angewendet: Vec<i32>,
    pub schon_da: Vec<i32>,
    /// Migrationen einer neueren Programmversion (nur Hinweis, kein Fehler).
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

/// Wendet alle fehlenden Migrationen an.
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

/// Nimmt die zuletzt angewendete Migration mit ihrem Rückwärtsskript zurück.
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
