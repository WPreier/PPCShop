// Co-Autor: OpenAI Codex
//! Datenbankzugang von PPCShop.
//!
//! * [`migration`]: Migrationslauf mit Protokoll (`migration.protokoll`),
//!   Prüfsumme je Datei und Rückwärtsskript (ShopPlan Kap. 36).
//! * [`journal`]: Buchen über `journal.buchen()` und Lesen der Kette.
//! * [`siegel`]: Siegel ablegen und lesen, Belegnummern (Migration 0002).
//! * [`protokoll`]: Exporte und Admin-Aktionen (Migration 0003).
//! * [`verbindung`]: TLS 1.3 mit X25519MLKEM768 zur Datenbank.

pub mod journal;
pub mod migration;
pub mod protokoll;
pub mod siegel;
pub mod verbindung;
pub mod webpfad;

pub use postgres;
