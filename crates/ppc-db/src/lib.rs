//! Datenbankzugang von PPCShop.
//!
//! * [`migration`]: Migrationslauf mit Protokoll (`migration.protokoll`),
//!   Prüfsumme je Datei und Rückwärtsskript (ShopPlan Kap. 36).
//! * [`journal`]: Buchen über `journal.buchen()` und Lesen der Kette.

pub mod journal;
pub mod migration;
pub mod siegel;
pub mod verbindung;

pub use postgres;
