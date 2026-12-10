//! Rückfall bei Ausfall von CRADiPa (Kap. 50 §3): der zuletzt gültige Pass
//! je GTIN, Land und Sprache liegt als Datei vor und wird mit Datum gezeigt.

use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

use crate::antworten::Pass;
use crate::client::{Cradipa, Fehler};

/// Gespeicherter Pass mit Zeitpunkt (Unix-Sekunden).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Eintrag {
    pub gespeichert: i64,
    pub pass: Pass,
}

/// Woher ein Pass stammt.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Quelle {
    Frisch,
    /// aus dem Zwischenspeicher, Stand vom angegebenen Zeitpunkt
    Zwischenspeicher {
        seit: i64,
    },
}

/// Ablage im Dateisystem (ein Ordner, eine Datei je Schlüssel).
#[derive(Debug, Clone)]
pub struct Zwischenspeicher {
    ordner: PathBuf,
}

fn einfach(s: &str) -> bool {
    !s.is_empty() && s.bytes().all(|b| b.is_ascii_alphanumeric())
}

impl Zwischenspeicher {
    pub fn neu(ordner: &Path) -> Result<Self, String> {
        std::fs::create_dir_all(ordner).map_err(|e| format!("{}: {e}", ordner.display()))?;
        Ok(Self {
            ordner: ordner.to_path_buf(),
        })
    }

    fn datei(&self, gtin: &str, land: &str, sprache: &str) -> Result<PathBuf, String> {
        let g14 = crate::gtin14(gtin).ok_or_else(|| format!("GTIN {gtin} ungültig"))?;
        if !einfach(land) || !einfach(sprache) {
            return Err("Land oder Sprache ungültig".into());
        }
        Ok(self.ordner.join(format!("{g14}-{land}-{sprache}.json")))
    }

    /// Schreibt atomar (temporäre Datei, dann Umbenennen).
    pub fn ablegen(
        &self,
        pass: &Pass,
        land: &str,
        sprache: &str,
        jetzt: i64,
    ) -> Result<(), String> {
        let ziel = self.datei(&pass.gtin, land, sprache)?;
        let tmp = ziel.with_extension("tmp");
        let e = Eintrag {
            gespeichert: jetzt,
            pass: pass.clone(),
        };
        let b = serde_json::to_vec(&e).map_err(|e| e.to_string())?;
        std::fs::write(&tmp, b).map_err(|e| e.to_string())?;
        std::fs::rename(&tmp, &ziel).map_err(|e| e.to_string())
    }

    pub fn lesen(&self, gtin: &str, land: &str, sprache: &str) -> Result<Option<Eintrag>, String> {
        let d = self.datei(gtin, land, sprache)?;
        match std::fs::read(&d) {
            Ok(b) => serde_json::from_slice(&b)
                .map(Some)
                .map_err(|e| e.to_string()),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(None),
            Err(e) => Err(e.to_string()),
        }
    }

    /// Holt den Pass frisch und legt ihn ab; ist CRADiPa nicht erreichbar,
    /// kommt der letzte gespeicherte Stand. Eine fachliche Ablehnung
    /// (z. B. 404 unbekannte GTIN) fällt nicht zurück.
    pub fn pass(
        &self,
        c: &Cradipa,
        gtin: &str,
        land: &str,
        sprache: &str,
        jetzt: i64,
    ) -> Result<(Pass, Quelle), Fehler> {
        match c.pass(gtin, land, sprache) {
            Ok(p) => {
                self.ablegen(&p, land, sprache, jetzt)
                    .map_err(Fehler::Lokal)?;
                Ok((p, Quelle::Frisch))
            }
            Err(f) if f.ausfall() => {
                match self.lesen(gtin, land, sprache).map_err(Fehler::Lokal)? {
                    Some(e) => Ok((
                        e.pass,
                        Quelle::Zwischenspeicher {
                            seit: e.gespeichert,
                        },
                    )),
                    None => Err(f),
                }
            }
            Err(f) => Err(f),
        }
    }
}
