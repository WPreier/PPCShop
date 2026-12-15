//! `ppc-admin`: Admin-API von PPCShop (ShopPlan Kap. 13, Modulwoche 5 Teil a).
//!
//! * [`webauthn`]: Prüfung von Passkeys (Registrierung, Anmeldung) auf AWS-LC,
//!   [`cbor`] und [`b64`] als kleine, strenge Leser dafür.
//! * [`stufe`]: vier Admin-Stufen (Kap. 41 §4, O-82) und Fristen.
//! * [`netz`]: nur Büronetz (O-30).
//! * [`dienst`]: Endpunkte, Sitzungen, Vorgänge der Stufe 4, Protokoll v1 für
//!   Maschinen (nur lesen).
//!
//! Die Fachendpunkte (Katalog, Preise, Läger, Kunden …) kommen in AP-6 und
//! nutzen dieselbe Stufenprüfung.

pub mod b64;
pub mod cbor;
pub mod dienst;
pub mod netz;
pub mod stufe;
pub mod webauthn;
