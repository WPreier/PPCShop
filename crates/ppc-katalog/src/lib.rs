// Co-author: OpenAI Codex
//! `ppc-katalog`: Catalogue and prices of PPCShop (ShopPlan, chap. 05, 07, 35, 47 A-25/A-26, 48 §4;
//! module week 4).
//!
//! * [`artikel`]: articles, manufacturers (GPSR Art. 19, actor for CRADiPa),
//!   Article groups with calculation rule,
//! * [`medien`]: up to 10 images and one 3D view per article, format
//!   detected from bytes, addressed to content,
//! * [`feed`]: Price lists of distributors (CSV with format per supplier)
//!   with plausibility test,
//! * [`db`]: the processes with database and journal (migration 0007),
//! * [`kompat`]: Category, characteristics and compatibility check with the
//!   Database (Migration 0008, rules in `ppc-kompat`).
//!
//! The calculation rules themselves are in `ppc-preis`; the GTIN test and the data envelope for
//! CRADiPa in `ppc-cradipa`.

pub mod artikel;
pub mod db;
pub mod feed;
pub mod kompat;
pub mod medien;
pub mod nachweis;

pub use ppc_preis::{Betrag, Bp, kalkulation::Rundung};
