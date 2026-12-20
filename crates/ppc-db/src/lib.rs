// Co-author: OpenAI Codex
//! Database access from PPCShop.
//!
//! * [`migration`]: Migration with protocol (`migration.protokoll`),
//!   Checklist per file and reverse script (ShopPlan, chap. 36).
//! * [`journal`]: Book over `journal.buchen()` and reading the chain.
//! * [`siegel`]: Place and read seals, document numbers (migration 0002).
//! * [`protokoll`]: Exports and admin actions (migration 0003).
//! * [`verbindung`]: TLS 1.3 with X25519MLKEM768 to the database.

pub mod journal;
pub mod migration;
pub mod outbox;
pub mod protokoll;
pub mod siegel;
pub mod verbindung;
pub mod webpfad;

pub use postgres;
