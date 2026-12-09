//! ```text
//! ppc-ledger siegeln <ausgabeordner>
//! ppc-ledger siegel-export <ausgabeordner>     alle abgelegten Siegel als Dateien
//! ppc-ledger siegel-seite <siegelordner> <index.html>   öffentliche Seite /siegel/
//! ppc-ledger veroeffentlicht <siegeldatei> <siegel_repo|worm> <ziel>
//!                                              bucht SIEGEL_VEROEFFENTLICHT (z. B. ziel = ppcshop-siegel@<commit>)
//! ppc-ledger zeitstempeln <siegelordner>      qualifizierte Zeitstempel für Siegel ohne Stempel
//! ppc-ledger worm-ablegen <siegelordner>      Siegel und Zeitstempel in den WORM-Speicher
//! ```
//! Umgebung:
//! * `PPC_DATABASE_URL` (Rolle ppc_ledger), `PPC_DATABASE_CA` für TLS.
//! * Signierdienst auf der Signier-VM: `PPC_SIGNER_URL`, `PPC_SIGNER_CLIENT`,
//!   `PPC_SIGNER_GEHEIMNIS` (Datei mit hex), `PPC_SIGNER_OEFFENTLICH` (Datei
//!   `<id>.oeffentlich.json`), optional `PPC_SIGNER_CA`.
//!   Ohne `PPC_SIGNER_URL` im selben Prozess: `PPC_SIGNER_SCHLUESSEL`, `PPC_SIGNER_ZUSTAND`.
//! * Zeitstempel: `PPC_TSA_URL`, `PPC_TSA_ANKER` (PEM der CA des Anbieters), optional `PPC_TSA_CA` (TLS).
//! * WORM: `PPC_WORM_ENDPUNKT`, `PPC_WORM_REGION`, `PPC_WORM_BUCKET`,
//!   `PPC_WORM_SCHLUESSEL_ID`, `PPC_WORM_GEHEIMNIS` (Datei), optional `PPC_WORM_CA`,
//!   `PPC_WORM_OHNE_ZEITSTEMPEL=1` (Siegel auch ohne Zeitstempel ablegen).

use std::path::Path;
use std::process::ExitCode;

fn main() -> ExitCode {
    let a: Vec<String> = std::env::args().skip(1).collect();
    let r = match a.iter().map(String::as_str).collect::<Vec<_>>().as_slice() {
        ["--version"] => {
            println!("ppc-ledger {}", env!("CARGO_PKG_VERSION"));
            Ok(())
        }
        ["siegeln", aus] => siegeln(aus),
        ["siegel-export", aus] => export(aus),
        ["veroeffentlicht", datei, art, ziel] => veroeffentlicht(datei, art, ziel),
        ["siegel-seite", ordner, aus] => siegel_seite(ordner, aus),
        ["zeitstempeln", ordner] => zeitstempeln(ordner),
        ["worm-ablegen", ordner] => worm_ablegen(ordner),
        _ => Err(
            "Aufruf: ppc-ledger siegeln <ordner> | siegel-export <ordner> \
                  | siegel-seite <ordner> <index.html> \
                  | veroeffentlicht <siegeldatei> <siegel_repo|worm> <ziel> \
                  | zeitstempeln <ordner> | worm-ablegen <ordner>"
                .into(),
        ),
    };
    match r {
        Ok(()) => ExitCode::SUCCESS,
        Err(e) => {
            eprintln!("{e}");
            ExitCode::from(1)
        }
    }
}

fn umgebung(n: &str) -> Result<String, String> {
    std::env::var(n).map_err(|_| format!("{n} fehlt"))
}

fn datei(n: &str) -> Result<Vec<u8>, String> {
    let p = umgebung(n)?;
    std::fs::read(&p).map_err(|e| format!("{n}={p}: {e}"))
}

fn netz(ca: &str) -> Result<ppc_netz::Einstellung, String> {
    Ok(ppc_netz::Einstellung {
        wurzeln_pem: std::env::var(ca)
            .ok()
            .map(|p| std::fs::read(&p))
            .transpose()
            .map_err(|e| format!("{ca}: {e}"))?,
        zeitgrenze: None,
    })
}

/// Signierdienst: über das Netz, wenn `PPC_SIGNER_URL` gesetzt ist, sonst im Prozess.
fn signierer() -> Result<(Box<dyn ppc_signer::SiegelSignieren>, String), String> {
    if let Ok(url) = std::env::var("PPC_SIGNER_URL") {
        let geheim = hex::decode(String::from_utf8_lossy(&datei("PPC_SIGNER_GEHEIMNIS")?).trim())
            .map_err(|_| "PPC_SIGNER_GEHEIMNIS: kein hex".to_string())?;
        let oeff: ppc_siegel::OeffentlicheSchluessel =
            serde_json::from_slice(&datei("PPC_SIGNER_OEFFENTLICH")?).map_err(|e| e.to_string())?;
        let id = oeff.id.clone();
        let c = ppc_signer::client::Entfernt::neu(
            &url,
            &umgebung("PPC_SIGNER_CLIENT")?,
            geheim,
            vec![oeff],
            &netz("PPC_SIGNER_CA")?,
        )?;
        return Ok((Box::new(c), id));
    }
    let pfad = umgebung("PPC_SIGNER_SCHLUESSEL")?;
    let paar = ppc_siegel::Schluesselpaar::aus_json(
        &std::fs::read_to_string(&pfad).map_err(|e| format!("{pfad}: {e}"))?,
    )?;
    let id = paar.id.clone();
    let s = ppc_signer::Signierer::neu(paar, umgebung("PPC_SIGNER_ZUSTAND")?)
        .map_err(|e| e.to_string())?;
    Ok((Box::new(s), id))
}

fn siegeln(aus: &str) -> Result<(), String> {
    let mut c = ppc_db::verbindung::verbinden_aus_umgebung(&umgebung("PPC_DATABASE_URL")?)?;
    let (signierer, id) = signierer()?;
    match ppc_ledger::siegeln(
        &mut c,
        signierer.as_ref(),
        &id,
        jiff::Timestamp::now(),
        Some(Path::new(aus)),
    )? {
        Some(s) => println!(
            "Siegel {} über seq {} bis {} ({} Belege)",
            s.siegel.nr, s.siegel.von_seq, s.siegel.bis_seq, s.siegel.anzahl_belege
        ),
        None => println!("nichts zu siegeln"),
    }
    Ok(())
}

fn zeitstempeln(ordner: &str) -> Result<(), String> {
    let mut c = ppc_db::verbindung::verbinden_aus_umgebung(&umgebung("PPC_DATABASE_URL")?)?;
    let anker = ppc_zeitstempel::anker_aus_pem(&String::from_utf8_lossy(&datei("PPC_TSA_ANKER")?))
        .map_err(|e| e.to_string())?;
    let d = ppc_ledger::TsaDienst {
        url: umgebung("PPC_TSA_URL")?,
        anker,
        agent: ppc_netz::client(&netz("PPC_TSA_CA")?)?,
    };
    let n = ppc_ledger::zeitstempeln(&mut c, &d, Some(Path::new(ordner)))?;
    println!("{} Zeitstempel geholt", n.len());
    Ok(())
}

fn worm_ablegen(ordner: &str) -> Result<(), String> {
    let mut c = ppc_db::verbindung::verbinden_aus_umgebung(&umgebung("PPC_DATABASE_URL")?)?;
    let w = ppc_ledger::Worm {
        zugang: ppc_worm::Zugang {
            endpunkt: umgebung("PPC_WORM_ENDPUNKT")?,
            region: std::env::var("PPC_WORM_REGION").unwrap_or_else(|_| "eu-central-1".into()),
            bucket: umgebung("PPC_WORM_BUCKET")?,
            schluessel_id: umgebung("PPC_WORM_SCHLUESSEL_ID")?,
            geheimnis: String::from_utf8_lossy(&datei("PPC_WORM_GEHEIMNIS")?)
                .trim()
                .to_string(),
        },
        agent: ppc_netz::client(&netz("PPC_WORM_CA")?)?,
    };
    let pflicht = std::env::var("PPC_WORM_OHNE_ZEITSTEMPEL").is_err();
    let jetzt = jiff::Timestamp::now();
    let heute = jiff::tz::Offset::UTC.to_datetime(jetzt).date();
    let n = ppc_ledger::worm_ablegen(&mut c, &w, Path::new(ordner), pflicht, heute, jetzt)?;
    println!("{} Siegel im WORM-Speicher abgelegt", n.len());
    Ok(())
}

fn export(aus: &str) -> Result<(), String> {
    let mut c = ppc_db::verbindung::verbinden_aus_umgebung(&umgebung("PPC_DATABASE_URL")?)?;
    let alle = ppc_db::siegel::alle(&mut c).map_err(|e| e.to_string())?;
    for s in &alle {
        ppc_ledger::veroeffentlichen(s, Path::new(aus))?;
    }
    ppc_ledger::zeitstempel_export(&mut c, Path::new(aus))?;
    println!("{} Siegel geschrieben", alle.len());
    Ok(())
}

fn veroeffentlicht(datei: &str, art: &str, ziel: &str) -> Result<(), String> {
    use ppc_db::protokoll::ExportArt;
    let art = match art {
        "siegel_repo" => ExportArt::SiegelRepo,
        "worm" => ExportArt::Worm,
        _ => return Err(format!("unbekannte Art {art} (siegel_repo oder worm)")),
    };
    let bytes = std::fs::read(datei).map_err(|e| format!("{datei}: {e}"))?;
    let s: ppc_siegel::Siegel =
        serde_json::from_slice(&bytes).map_err(|e| format!("{datei}: {e}"))?;
    let mut c = ppc_db::verbindung::verbinden_aus_umgebung(&umgebung("PPC_DATABASE_URL")?)?;
    // Fachliches Datum in UTC; der Timer läuft nachts, der Tag ist derselbe wie in Wien.
    let heute = jiff::tz::Offset::UTC
        .to_datetime(jiff::Timestamp::now())
        .date();
    let v = ppc_ledger::veroeffentlicht(&mut c, s.siegel.nr, &bytes, art, ziel, heute)?;
    if v.neu {
        println!("Siegel {} veröffentlicht: seq {}", s.siegel.nr, v.seq);
    } else {
        println!(
            "Siegel {} war schon als veröffentlicht gebucht (seq {})",
            s.siegel.nr, v.seq
        );
    }
    Ok(())
}

/// Liest alle `siegel-*.json` eines Ordners und schreibt die Seite; braucht keine Datenbank.
fn siegel_seite(ordner: &str, aus: &str) -> Result<(), String> {
    let mut pfade: Vec<_> = std::fs::read_dir(ordner)
        .map_err(|e| format!("{ordner}: {e}"))?
        .filter_map(|e| e.ok().map(|e| e.path()))
        .filter(|p| {
            p.file_name()
                .and_then(|n| n.to_str())
                .is_some_and(|n| n.starts_with("siegel-") && n.ends_with(".json"))
        })
        .collect();
    pfade.sort();
    let mut alle = Vec::with_capacity(pfade.len());
    for p in &pfade {
        let t = std::fs::read(p).map_err(|e| format!("{}: {e}", p.display()))?;
        let s: ppc_siegel::Siegel =
            serde_json::from_slice(&t).map_err(|e| format!("{}: {e}", p.display()))?;
        alle.push(s);
    }
    alle.sort_by_key(|s| s.siegel.nr);
    let relativ = Path::new(ordner)
        .file_name()
        .and_then(|n| n.to_str())
        .map(|n| format!("{n}/"))
        .unwrap_or_default();
    let tsr = |nr: u64| {
        Path::new(ordner)
            .join(format!("siegel-{nr:06}.tsr"))
            .exists()
    };
    let html = ppc_ledger::seite::seite(&alle, &relativ, &tsr)?;
    std::fs::write(aus, html).map_err(|e| format!("{aus}: {e}"))?;
    println!("Seite mit {} Siegeln geschrieben", alle.len());
    Ok(())
}
