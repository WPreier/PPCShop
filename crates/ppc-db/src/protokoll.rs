//! Exporte und Admin-Aktionen (Migration 0003).
//!
//! Beide ergänzen ein Journal-Ereignis um strukturierte Felder und laufen in
//! der Transaktion des Aufrufers: Ereignis und Zeile entstehen zusammen oder
//! gar nicht.

use jiff::civil::Date;
use postgres::GenericClient;
use ppc_journal::kanon;
use serde_json::json;
use uuid::Uuid;

use crate::journal::{self, Antrag, Gebucht};

/// Art eines Exports (`journal.export.art`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ExportArt {
    /// BuErf-Paket an die Steuerberatung (Ereignis EXPORT_BUERF).
    Buerf,
    /// Siegel im öffentlichen Repository `ppcshop-siegel` (Ereignis SIEGEL_VEROEFFENTLICHT).
    SiegelRepo,
    /// Siegel im WORM-Speicher (Ereignis SIEGEL_VEROEFFENTLICHT, O-09).
    Worm,
}

impl ExportArt {
    pub fn als_text(self) -> &'static str {
        match self {
            Self::Buerf => "buerf",
            Self::SiegelRepo => "siegel_repo",
            Self::Worm => "worm",
        }
    }
}

/// Eine Zeile in `journal.export`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Export {
    pub art: ExportArt,
    pub von_seq: i64,
    pub bis_seq: i64,
    pub siegel_nr: Option<i64>,
    pub datei_sha256: [u8; 32],
    /// Wohin: z. B. `ppcshop-siegel@<commit>` oder der Name des BuErf-Pakets.
    pub ziel: String,
}

/// Legt die Export-Zeile zum schon gebuchten Ereignis `event_id` ab.
pub fn export_ablegen<C: GenericClient>(
    c: &mut C,
    event_id: Uuid,
    e: &Export,
) -> Result<(), postgres::Error> {
    c.execute(
        "SELECT journal.export_ablegen($1, $2, $3, $4, $5, $6, $7)",
        &[
            &event_id,
            &e.art.als_text(),
            &e.von_seq,
            &e.bis_seq,
            &e.siegel_nr,
            &e.datei_sha256.as_slice(),
            &e.ziel,
        ],
    )?;
    Ok(())
}

/// Bestätigung einer Admin-Aktion je Stufe (ShopPlan Kap. 41 Abschnitt 4, O-82).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Bestaetigung {
    /// Stufe 2.
    Keine,
    /// Stufe 3: erneute Passkey-Bestätigung.
    Passkey,
    /// Stufe 3: Freigabesitzung bis 15 min.
    Freigabesitzung,
    /// Stufe 4: servergebundene Transaktionsbestätigung am zweiten Gerät.
    Transaktionsbestaetigung,
    /// Nur Erstzugang `admin.einrichten` über die Server-Konsole (Migration 0010).
    ServerKonsole,
}

impl Bestaetigung {
    pub fn als_text(self) -> &'static str {
        match self {
            Self::Keine => "keine",
            Self::Passkey => "passkey",
            Self::Freigabesitzung => "freigabesitzung",
            Self::Transaktionsbestaetigung => "transaktionsbestaetigung",
            Self::ServerKonsole => "server_konsole",
        }
    }
}

/// Eine Admin-Aktion der Stufen 2 bis 4.
#[derive(Debug, Clone)]
pub struct AdminAktion {
    pub admin: String,
    pub stufe: i16,
    /// Kurzname wie `preis.freigeben` (Kleinbuchstaben, Ziffern, `_` und `.`).
    pub aktion: String,
    pub grund: String,
    pub bestaetigung: Bestaetigung,
    /// IT-Ticket aus dem Ticketsystem (Kap. 48), falls die Aktion zu einem offenen Punkt gehört.
    pub it_ticket_id: Option<String>,
    pub business_date: Date,
    /// Fachlicher Bezug im Journal (z. B. Belegnummer), sonst leer.
    pub geschaefts_ref: String,
    /// Weitere Angaben; nur Pseudonyme, keine Klartext-Personendaten (Kap. 06).
    pub details: serde_json::Value,
}

/// Bucht ADMIN_AKTION und legt die Zeile in `journal.admin_aktion` ab (Rolle `ppc_core`).
pub fn admin_aktion_buchen<C: GenericClient>(
    c: &mut C,
    a: &AdminAktion,
) -> Result<Gebucht, String> {
    let payload = json!({
        "admin": a.admin,
        "stufe": a.stufe,
        "aktion": a.aktion,
        "grund": a.grund,
        "bestaetigung": a.bestaetigung.als_text(),
        "ticket_id": a.it_ticket_id,
        "details": a.details,
    });
    let antrag = Antrag {
        event_id: Uuid::new_v4(),
        typ: "ADMIN_AKTION".into(),
        schema_version: 1,
        business_date: a.business_date,
        actor: a.admin.clone(),
        payload_kanon: kanon::kanonisch(&payload).map_err(|e| e.to_string())?,
        geschaefts_ref: a.geschaefts_ref.clone(),
        vorgang_id: None,
        refs_event_id: None,
        doc_sha256: Vec::new(),
    };
    let g = journal::buchen(c, &antrag).map_err(|e| fehler(&e))?;
    c.execute(
        "SELECT journal.admin_aktion_ablegen($1, $2, $3, $4, $5, $6, $7)",
        &[
            &antrag.event_id,
            &a.admin,
            &a.stufe,
            &a.aktion,
            &a.grund,
            &a.bestaetigung.als_text(),
            &a.it_ticket_id,
        ],
    )
    .map_err(|e| fehler(&e))?;
    Ok(g)
}

pub(crate) fn fehler(e: &postgres::Error) -> String {
    e.as_db_error()
        .map(|d| d.message().to_string())
        .unwrap_or_else(|| e.to_string())
}
