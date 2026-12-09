//! `ppc-signer`: Signierdienst auf eigener VM (ShopPlan Kap. 06).
//!
//! Regeln aus dem Plan, hier umgesetzt:
//! * je Zweck eigene Schlüssel; ein Schlüssel signiert nur seinen Zweck,
//! * signiert nur Inhalte in erwarteter Form: ein Journal-Siegel muss lückenlos
//!   an das zuletzt signierte Siegel anschließen (Nummer, `seq`, Vorgänger-Hash),
//! * jede Signatur wird mit Zweck, Hash und Zeitpunkt protokolliert.
//!
//! Netzbetrieb auf der Signier-VM: [`dienst`] (Server) und [`client`], Protokoll
//! mit HMAC-signierten Anfragen je Client in [`protokoll`]
//! (Schnittstellenbeschreibung `docs/schnittstellen/signierdienst.md`).

pub mod client;
pub mod dienst;
pub mod protokoll;

use std::fs::{self, OpenOptions};
use std::io::Write;
use std::path::{Path, PathBuf};

use ppc_siegel::{Schluesselpaar, Siegel, Siegelkoerper, Zweck};
use serde::{Deserialize, Serialize};

/// Der Signierdienst für einen Schlüssel.
#[derive(Debug)]
pub struct Signierer {
    paar: Schluesselpaar,
    /// Ordner für Zustand (`letztes-siegel.json`) und Protokoll (`protokoll.jsonl`).
    ordner: PathBuf,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Ablehnung {
    FalscherZweck(Zweck),
    Form(String),
    Anschluss(String),
    Speicher(String),
}

impl std::fmt::Display for Ablehnung {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::FalscherZweck(z) => {
                write!(f, "Schlüssel ist für {z:?}, nicht für Journal-Siegel")
            }
            Self::Form(e) => write!(f, "abgelehnt, Form: {e}"),
            Self::Anschluss(e) => write!(f, "abgelehnt, kein Anschluss an das letzte Siegel: {e}"),
            Self::Speicher(e) => write!(f, "Zustand/Protokoll: {e}"),
        }
    }
}

impl std::error::Error for Ablehnung {}

#[derive(Serialize, Deserialize)]
struct Protokollzeile<'a> {
    zeit: String,
    zweck: Zweck,
    schluessel: &'a str,
    nr: u64,
    sha256: String,
}

/// Etwas, das Journal-Siegel signiert: im selben Prozess ([`Signierer`]) oder
/// über das Netz ([`client::Entfernt`]).
pub trait SiegelSignieren {
    fn signieren_lassen(&self, k: &Siegelkoerper) -> Result<Siegel, String>;
}

impl SiegelSignieren for Signierer {
    fn signieren_lassen(&self, k: &Siegelkoerper) -> Result<Siegel, String> {
        self.siegel_signieren(k).map_err(|e| e.to_string())
    }
}

impl Signierer {
    /// Öffentliche Schlüssel dieses Signierers.
    pub fn oeffentlich(&self) -> Result<ppc_siegel::OeffentlicheSchluessel, String> {
        self.paar.oeffentlich()
    }

    /// Zweck des Schlüssels.
    pub fn zweck(&self) -> Zweck {
        self.paar.zweck
    }

    pub fn neu(paar: Schluesselpaar, ordner: impl Into<PathBuf>) -> Result<Self, Ablehnung> {
        let ordner = ordner.into();
        fs::create_dir_all(&ordner).map_err(|e| Ablehnung::Speicher(e.to_string()))?;
        Ok(Self { paar, ordner })
    }

    fn zustand_pfad(&self) -> PathBuf {
        self.ordner.join("letztes-siegel.json")
    }

    /// Das zuletzt signierte Siegel, falls es eines gibt.
    pub fn letztes(&self) -> Result<Option<Siegel>, Ablehnung> {
        lesen(&self.zustand_pfad())
    }

    /// Signiert ein Journal-Siegel, wenn es lückenlos anschließt.
    pub fn siegel_signieren(&self, k: &Siegelkoerper) -> Result<Siegel, Ablehnung> {
        if self.paar.zweck != Zweck::Journal {
            return Err(Ablehnung::FalscherZweck(self.paar.zweck));
        }
        form_pruefen(k)?;
        let letztes = self.letztes()?;
        // Wiederholung derselben Anfrage (z. B. die Ablage in der Datenbank ist
        // danach gescheitert): dasselbe Siegel noch einmal ausgeben, nicht neu signieren.
        if let Some(l) = &letztes
            && l.siegel == *k
        {
            return Ok(l.clone());
        }
        let (nr, von, vorgaenger) = match letztes {
            None => (1, 1, "0".repeat(64)),
            Some(l) => (
                l.siegel.nr + 1,
                l.siegel.bis_seq + 1,
                hex::encode(
                    l.siegel
                        .hash()
                        .map_err(|e| Ablehnung::Form(e.to_string()))?,
                ),
            ),
        };
        if k.nr != nr {
            return Err(Ablehnung::Anschluss(format!("nr {} statt {nr}", k.nr)));
        }
        if k.von_seq != von {
            return Err(Ablehnung::Anschluss(format!(
                "von_seq {} statt {von}",
                k.von_seq
            )));
        }
        if k.vorgaenger != vorgaenger {
            return Err(Ablehnung::Anschluss("vorgaenger passt nicht".into()));
        }
        let s = ppc_siegel::signieren(k, &self.paar).map_err(|e| Ablehnung::Form(e.to_string()))?;
        self.protokollieren(&s)?;
        let text =
            serde_json::to_string_pretty(&s).map_err(|e| Ablehnung::Speicher(e.to_string()))?;
        let tmp = self.ordner.join("letztes-siegel.json.neu");
        fs::write(&tmp, text).map_err(|e| Ablehnung::Speicher(e.to_string()))?;
        fs::rename(&tmp, self.zustand_pfad()).map_err(|e| Ablehnung::Speicher(e.to_string()))?;
        Ok(s)
    }

    fn protokollieren(&self, s: &Siegel) -> Result<(), Ablehnung> {
        let zeile = Protokollzeile {
            zeit: jiff::Timestamp::now().to_string(),
            zweck: self.paar.zweck,
            schluessel: &self.paar.id,
            nr: s.siegel.nr,
            sha256: hex::encode(
                s.siegel
                    .hash()
                    .map_err(|e| Ablehnung::Form(e.to_string()))?,
            ),
        };
        let mut f = OpenOptions::new()
            .create(true)
            .append(true)
            .open(self.ordner.join("protokoll.jsonl"))
            .map_err(|e| Ablehnung::Speicher(e.to_string()))?;
        let text = serde_json::to_string(&zeile).map_err(|e| Ablehnung::Speicher(e.to_string()))?;
        writeln!(f, "{text}").map_err(|e| Ablehnung::Speicher(e.to_string()))?;
        f.sync_all().map_err(|e| Ablehnung::Speicher(e.to_string()))
    }
}

fn lesen(p: &Path) -> Result<Option<Siegel>, Ablehnung> {
    match fs::read_to_string(p) {
        Ok(t) => serde_json::from_str(&t)
            .map(Some)
            .map_err(|e| Ablehnung::Speicher(format!("{}: {e}", p.display()))),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(None),
        Err(e) => Err(Ablehnung::Speicher(e.to_string())),
    }
}

fn form_pruefen(k: &Siegelkoerper) -> Result<(), Ablehnung> {
    let hex64 = |s: &str| {
        s.len() == 64
            && s.bytes()
                .all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b))
    };
    if k.art != "PPC-SIEGEL" || k.version != 1 {
        return Err(Ablehnung::Form("art/version".into()));
    }
    if k.bis_seq < k.von_seq {
        return Err(Ablehnung::Form("bis_seq vor von_seq".into()));
    }
    if !hex64(&k.letzter_hash) || !hex64(&k.merkle_wurzel) || !hex64(&k.vorgaenger) {
        return Err(Ablehnung::Form(
            "Hashes müssen 64 Hex-Zeichen (klein) sein".into(),
        ));
    }
    if k.erstellt.parse::<jiff::Timestamp>().is_err() {
        return Err(Ablehnung::Form(
            "erstellt ist kein RFC-3339-Zeitpunkt".into(),
        ));
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn koerper(nr: u64, von: u64, bis: u64, vorgaenger: String) -> Siegelkoerper {
        Siegelkoerper {
            art: "PPC-SIEGEL".into(),
            version: 1,
            nr,
            von_seq: von,
            bis_seq: bis,
            letzter_hash: "ab".repeat(32),
            merkle_wurzel: "cd".repeat(32),
            anzahl_belege: 0,
            erstellt: "2027-01-04T23:59:59Z".into(),
            vorgaenger,
            schluessel: "journal-t".into(),
        }
    }

    fn ordner() -> PathBuf {
        let p = std::env::temp_dir().join(format!("ppc-signer-test-{}", hex::encode(rand8())));
        fs::create_dir_all(&p).unwrap();
        p
    }

    fn rand8() -> [u8; 8] {
        let t = jiff::Timestamp::now().as_nanosecond() as u64;
        (t ^ u64::from(std::process::id()).rotate_left(32)).to_be_bytes()
    }

    #[test]
    fn nur_lueckenlose_siegel() {
        let o = ordner();
        let s = Signierer::neu(
            Schluesselpaar::erzeugen("journal-t", Zweck::Journal).unwrap(),
            &o,
        )
        .unwrap();
        // Erstes Siegel muss nr 1 ab seq 1 mit Null-Vorgänger sein.
        assert!(matches!(
            s.siegel_signieren(&koerper(2, 1, 5, "0".repeat(64))),
            Err(Ablehnung::Anschluss(_))
        ));
        let a = s
            .siegel_signieren(&koerper(1, 1, 5, "0".repeat(64)))
            .unwrap();
        let h = hex::encode(a.siegel.hash().unwrap());
        // Lücke (von 7 statt 6) und falscher Vorgänger werden abgelehnt.
        assert!(matches!(
            s.siegel_signieren(&koerper(2, 7, 9, h.clone())),
            Err(Ablehnung::Anschluss(_))
        ));
        assert!(matches!(
            s.siegel_signieren(&koerper(2, 6, 9, "1".repeat(64))),
            Err(Ablehnung::Anschluss(_))
        ));
        // Genau dieselbe Anfrage noch einmal: dasselbe Siegel, keine neue Signatur.
        assert_eq!(
            s.siegel_signieren(&koerper(1, 1, 5, "0".repeat(64)))
                .unwrap(),
            a
        );
        // Ein anderes Siegel Nr. 1 geht nicht.
        assert!(
            s.siegel_signieren(&koerper(1, 1, 6, "0".repeat(64)))
                .is_err()
        );
        s.siegel_signieren(&koerper(2, 6, 9, h)).unwrap();
        let protokoll = fs::read_to_string(o.join("protokoll.jsonl")).unwrap();
        assert_eq!(protokoll.lines().count(), 2);
        fs::remove_dir_all(o).unwrap();
    }

    #[test]
    fn falscher_zweck() {
        let o = ordner();
        let s = Signierer::neu(
            Schluesselpaar::erzeugen("journal-t", Zweck::Release).unwrap(),
            &o,
        )
        .unwrap();
        assert_eq!(
            s.siegel_signieren(&koerper(1, 1, 5, "0".repeat(64))),
            Err(Ablehnung::FalscherZweck(Zweck::Release))
        );
        fs::remove_dir_all(o).unwrap();
    }

    #[test]
    fn falsche_form() {
        let o = ordner();
        let s = Signierer::neu(
            Schluesselpaar::erzeugen("journal-t", Zweck::Journal).unwrap(),
            &o,
        )
        .unwrap();
        let mut k = koerper(1, 1, 5, "0".repeat(64));
        k.letzter_hash = "XY".into();
        assert!(matches!(s.siegel_signieren(&k), Err(Ablehnung::Form(_))));
        let k = koerper(1, 5, 4, "0".repeat(64));
        assert!(matches!(s.siegel_signieren(&k), Err(Ablehnung::Form(_))));
        fs::remove_dir_all(o).unwrap();
    }
}
