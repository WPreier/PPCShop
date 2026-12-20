// Co-author: OpenAI Codex
//! Journal of PPCShop (ShopPlan, chap. 06 and 40).
//!
//! * [`kanon`]: canonical JSON according to RFC 8785 with the contents rules from chap. 40
//!   (no floating point numbers; amounts and quantities as strings).
//! * [`hash`]: Hash contract Event version 1.
//! * [`kette`]: Hash chain check (unsolicited) `seq`==References==
//! * [`merkle`]: Merkle tree about cover hashes like RFC 9162.
//! * [`vektoren`]: Reading and testing of test vectors `journal/vektoren-v1.json`.
//!
//! Die Datenbankfunktion `journal.buchen()` rechnet denselben Hash in SQL;
//! `ppc-verify` He is expected to be written with his own separate code for a third time.

pub mod hash;
pub mod kanon;
pub mod kette;
pub mod merkle;
pub mod vektoren;

pub use hash::{Ereignis, NULL_HASH, VERTRAG_VERSION};
