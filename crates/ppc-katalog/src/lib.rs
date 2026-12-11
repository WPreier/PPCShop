//! `ppc-katalog`: Katalog und Preise von PPCShop (ShopPlan Kap. 05, 07, 35,
//! 47 A-25/A-26, 48 §4; Modulwoche 4).
//!
//! * [`artikel`]: Artikel, Hersteller (GPSR Art. 19, Akteur für CRADiPa),
//!   Artikelgruppen mit Kalkulationsregel,
//! * [`medien`]: bis zu 10 Bilder und eine 3D-Ansicht je Artikel, Format
//!   aus den Bytes erkannt, inhaltsadressiert,
//! * [`feed`]: Preislisten der Distributoren (CSV mit Format je Lieferant)
//!   mit Plausibilitätsprüfung,
//! * [`db`]: die Abläufe mit Datenbank und Journal (Migration 0007),
//! * [`kompat`]: Kategorie, Merkmale und Kompatibilitätsprüfung mit der
//!   Datenbank (Migration 0008, Regeln in `ppc-kompat`).
//!
//! Die Rechenregeln selbst stehen in `ppc-preis`; die GTIN-Prüfung und der
//! Datenumschlag für CRADiPa in `ppc-cradipa`.

pub mod artikel;
pub mod db;
pub mod feed;
pub mod kompat;
pub mod medien;
