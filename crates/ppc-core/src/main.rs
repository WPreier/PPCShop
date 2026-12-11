//! `ppc-core`: Katalog, Preis, Kunde, Auftrag, Beleg, Zahlung … (ShopPlan Kap. 02).
//!
//! Stand 0.5.0: Datenbank-Migrationen, Journal-Export, Preisläufe (A-25)
//! und Fristen der Preisfreigabe (A-26, O-94).
//!
//! ```text
//! PPC_DATABASE_URL=postgres://… ppc-core migrieren
//! PPC_DATABASE_URL=postgres://… ppc-core zuruecknehmen
//! PPC_DATABASE_URL=postgres://… ppc-core journal-export > journal.jsonl
//! PPC_DATABASE_URL=postgres://… ppc-core preise-berechnen <lieferant>
//! PPC_DATABASE_URL=postgres://… ppc-core preisfristen
//! PPC_DATABASE_URL=postgres://… ppc-core reservierungen-ablaufen
//! PPC_DATABASE_URL=postgres://… ppc-core offene-punkte
//! ppc-core aufgabentypen
//! ppc-core --version
//! ```
//!
//! Über das Netz nur mit TLS 1.3 und X25519MLKEM768 (ADR-30):
//! `PPC_DATABASE_CA` = Wurzelzertifikate (PEM); `PPC_DATABASE_TLS_RUECKFALL=1`
//! erlaubt den gezählten klassischen Rückfall. Ohne TLS nur über einen
//! lokalen Unix-Socket (Host beginnt mit `/`).

use std::process::ExitCode;

use ppc_db::migration;
use ppc_db::verbindung;

fn main() -> ExitCode {
    let befehl = std::env::args().nth(1).unwrap_or_default();
    match befehl.as_str() {
        "--version" => {
            println!("ppc-core {}", env!("CARGO_PKG_VERSION"));
            ExitCode::SUCCESS
        }
        "aufgabentypen" => {
            // Kap. 48 §2.4: die Tabelle im Plan wird aus dem Code erzeugt.
            print!("{}", ppc_aufgabe::katalog_markdown());
            ExitCode::SUCCESS
        }
        "migrieren"
        | "zuruecknehmen"
        | "journal-export"
        | "preise-berechnen"
        | "preisfristen"
        | "reservierungen-ablaufen"
        | "offene-punkte" => mit_datenbank(&befehl),
        _ => {
            eprintln!(
                "Aufruf: ppc-core migrieren | zuruecknehmen | journal-export | preise-berechnen <lieferant> | preisfristen | reservierungen-ablaufen | offene-punkte | aufgabentypen | --version"
            );
            ExitCode::from(2)
        }
    }
}

fn mit_datenbank(befehl: &str) -> ExitCode {
    let Ok(url) = std::env::var("PPC_DATABASE_URL") else {
        eprintln!("PPC_DATABASE_URL fehlt");
        return ExitCode::from(2);
    };
    let mut c = match verbindung::verbinden_aus_umgebung(&url) {
        Ok(c) => c,
        Err(e) => {
            eprintln!("{e}");
            return ExitCode::from(1);
        }
    };
    if matches!(
        befehl,
        "preise-berechnen" | "preisfristen" | "reservierungen-ablaufen" | "offene-punkte"
    ) {
        return preise(&mut c, befehl);
    }
    if befehl == "journal-export" {
        // JSON Lines auf stdout, prüfbar mit `ppc-verify kette <datei>`.
        let mut aus = std::io::BufWriter::new(std::io::stdout().lock());
        return match ppc_db::journal::export_jsonl(&mut c, 1, &mut aus) {
            Ok(n) => {
                eprintln!("{n} Ereignisse exportiert");
                ExitCode::SUCCESS
            }
            Err(e) => {
                eprintln!("{e}");
                ExitCode::from(1)
            }
        };
    }
    let ergebnis = if befehl == "migrieren" {
        migration::migrieren(&mut c).map(|l| {
            format!(
                "angewendet {:?}, schon da {:?}, neuere Version {:?}",
                l.angewendet, l.schon_da, l.neuere
            )
        })
    } else {
        migration::zuruecknehmen(&mut c).map(|n| format!("Migration {n:04} zurückgenommen"))
    };
    match ergebnis {
        Ok(t) => {
            println!("{t}");
            ExitCode::SUCCESS
        }
        Err(e) => {
            eprintln!("{e}");
            ExitCode::from(1)
        }
    }
}

/// Preislauf nach einem Feed-Lauf bzw. Fristprüfung (systemd-Timer).
fn preise(c: &mut ppc_db::postgres::Client, befehl: &str) -> ExitCode {
    use ppc_katalog::db::{self, Zeit};
    let z = Zeit::jetzt();
    let lieferant = std::env::args().nth(2);
    let ergebnis = c
        .transaction()
        .map_err(|e| e.to_string())
        .and_then(|mut tx| {
            let text = if befehl == "reservierungen-ablaufen" {
                // G-04: Fristenlauf für Reservierungen (systemd-Timer, jede Minute).
                let frei = ppc_lager::db::reservierungen_ablaufen(&mut tx, &z)?;
                format!("{} Reservierungen abgelaufen und frei", frei.len())
            } else if befehl == "offene-punkte" {
                ppc_aufgabe::offene(&mut tx)?
                    .iter()
                    .map(|p| {
                        format!(
                            "{} [{}] {} {}: {}",
                            p.nummer,
                            p.prioritaet.als_text(),
                            p.typ.als_text(),
                            p.bezug,
                            p.satz
                        )
                    })
                    .collect::<Vec<_>>()
                    .join("\n")
            } else if befehl == "preisfristen" {
                let gesperrt = db::fristen_pruefen(&mut tx, &z)?;
                format!(
                    "{} Artikel vorübergehend nicht bestellbar: {gesperrt:?}",
                    gesperrt.len()
                )
            } else {
                let l = lieferant.ok_or("Aufruf: ppc-core preise-berechnen <lieferant>")?;
                let e = db::preise_berechnen_lieferant(&mut tx, &l, &Default::default(), &z)?;
                // Neue Lieferantenlage: Nachbestellvorschläge auffrischen (Kap. 48 §3.3).
                for (nr, _) in &e {
                    ppc_lager::db::mindestlager_pruefen(&mut tx, nr, &z)?;
                }
                e.iter()
                    .map(|(nr, x)| format!("{nr}: {x:?}"))
                    .collect::<Vec<_>>()
                    .join("\n")
            };
            tx.commit().map_err(|e| e.to_string())?;
            Ok(text)
        });
    match ergebnis {
        Ok(t) => {
            println!("{t}");
            ExitCode::SUCCESS
        }
        Err(e) => {
            eprintln!("{e}");
            ExitCode::from(1)
        }
    }
}
