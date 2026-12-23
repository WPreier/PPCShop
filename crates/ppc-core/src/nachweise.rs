//! Daily check of the evidence against CRADiPa (SD-04, chapter 50, migration 0025).
//!
//! | Variable | Purpose |
//! |---|---|
//! | `PPC_CRADIPA_URL` | Address of CRADiPa; without it only the validity is checked |
//! | `PPC_CRADIPA_GEHEIMNIS` | File with the shared key (at least 32 characters) |
//! | `PPC_CRADIPA_CLIENT` | optional: name of the shop at CRADiPa, default `ppcshop` |
//! | `PPC_CRADIPA_CA` | optional: own root certificate (PEM) |

use std::process::ExitCode;

use ppc_cradipa::client::{Cradipa, Fehler};
use ppc_db::postgres::Client;
use ppc_katalog::db::Zeit;
use ppc_katalog::nachweis::{self, LAND};

fn datei(n: &str) -> Result<Vec<u8>, String> {
    let pfad = std::env::var(n).map_err(|_| format!("{n} fehlt"))?;
    std::fs::read(&pfad).map_err(|e| format!("{pfad}: {e}"))
}

fn client() -> Result<Option<Cradipa>, String> {
    let Ok(url) = std::env::var("PPC_CRADIPA_URL") else {
        return Ok(None);
    };
    let name = std::env::var("PPC_CRADIPA_CLIENT").unwrap_or_else(|_| "ppcshop".into());
    let ca = std::env::var_os("PPC_CRADIPA_CA")
        .map(|_| datei("PPC_CRADIPA_CA"))
        .transpose()?;
    let geheimnis = datei("PPC_CRADIPA_GEHEIMNIS")?.trim_ascii().to_vec();
    Cradipa::neu(&url, &name, geheimnis, ca).map(Some)
}

/// Asks CRADiPa about every article on sale. No transaction is open during a call. If CRADiPa is
/// down, the stored evidence counts until its end.
fn abgleichen(
    c: &mut Client,
    cradipa: &Cradipa,
    meldungen: &mut Vec<String>,
) -> Result<usize, String> {
    let mut neu = 0;
    for (nr, gtin) in nachweis::zu_pruefen(c)? {
        let z = Zeit::jetzt();
        let stand = match cradipa.produkt_bewerten(&gtin, LAND, &z.datum.to_string()) {
            Ok(s) => s,
            // No file yet: the article stays without evidence, the open point says so.
            Err(Fehler::Abgelehnt { status: 404, .. }) => continue,
            Err(e) if e.ausfall() => {
                meldungen.push(e.to_string());
                break;
            }
            Err(e) => {
                meldungen.push(format!("{nr}: {e}"));
                continue;
            }
        };
        let mut tx = c.transaction().map_err(|e| e.to_string())?;
        match nachweis::uebernehmen(&mut tx, &nr, LAND, &stand, &z) {
            Ok(gespeichert) => {
                tx.commit().map_err(|e| e.to_string())?;
                neu += usize::from(gespeichert);
            }
            Err(e) => meldungen.push(e),
        }
    }
    Ok(neu)
}

pub fn pruefen(c: &mut Client) -> ExitCode {
    let mut meldungen = Vec::new();
    let r = (|| {
        let neu = match client()? {
            Some(cradipa) => abgleichen(c, &cradipa, &mut meldungen)?,
            None => 0,
        };
        let mut tx = c.transaction().map_err(|e| e.to_string())?;
        let gesperrt = nachweis::lage_melden(&mut tx, &Zeit::jetzt())?;
        tx.commit().map_err(|e| e.to_string())?;
        Ok::<_, String>(format!(
            "{neu} Nachweise neu gespeichert, {gesperrt} Artikel im Verkauf ohne gültigen Nachweis"
        ))
    })();
    match r {
        Ok(t) => println!("{}", ppc_sprache::text(t)),
        Err(e) => meldungen.push(e),
    }
    for m in &meldungen {
        eprintln!("{}", ppc_sprache::text(m));
    }
    if meldungen.is_empty() {
        ExitCode::SUCCESS
    } else {
        ExitCode::FAILURE
    }
}
