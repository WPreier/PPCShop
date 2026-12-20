// Co-author: OpenAI Codex
//! `ppc-admin`: Admin API from PPCShop (ShopPlan, chap. 13, module week 5 part a).
//!
//! * [`webauthn`]: Examination of passkeys (registration, registration) on AWS-LC,
//!   [`cbor`] and [`b64`] as a small, strict reader for it.
//! * [`stufe`]: four admin levels (Ch. 41 §4, O-82) and deadlines.
//! * [`netz`]: Office network only (O-30).
//! * [`dienst`]: Endpoints, meetings, Stage 4, Protocol v1 for
//!   Machines (read only).
//!
//! The technical endpoints (catalogue, prices, sellers, customers ...) come in AP-6 and use the
//! same step test.

pub mod b64;
pub mod cbor;
pub mod dienst;
pub mod netz;
pub mod stufe;
pub mod webauthn;
