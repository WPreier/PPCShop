//! Journal von PPCShop (ShopPlan Kap. 06 und 40).
//!
//! * [`kanon`]: kanonisches JSON nach RFC 8785 mit den Inhaltsregeln aus Kap. 40
//!   (keine Gleitkommazahlen; Beträge und Mengen als Zeichenketten).
//! * [`hash`]: Hash-Vertrag Ereignis-Version 1.
//! * [`kette`]: Prüfung der Hash-Kette (lückenlose `seq`, richtige Vorgänger).
//! * [`merkle`]: Merkle-Baum über Beleg-Hashes wie RFC 9162.
//! * [`vektoren`]: Lesen und Prüfen der Testvektoren `journal/vektoren-v1.json`.
//!
//! Die Datenbankfunktion `journal.buchen()` rechnet denselben Hash in SQL;
//! `ppc-verify` rechnet ihn ein drittes Mal mit eigenem, getrennt geschriebenem Code.

pub mod hash;
pub mod kanon;
pub mod kette;
pub mod merkle;
pub mod vektoren;

pub use hash::{Ereignis, NULL_HASH, VERTRAG_VERSION};
