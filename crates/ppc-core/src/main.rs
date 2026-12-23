// Co-author: OpenAI Codex
//! Core operator commands. Run without arguments for the command list.
//! Configure PPC_DATABASE_URL and, for TCP, PPC_DATABASE_CA.
//! Local Unix sockets may use a host path without TLS.

mod nachweise;
mod tickets;

use std::process::ExitCode;

use ppc_db::migration;
use ppc_db::verbindung;

fn main() -> ExitCode {
    let befehl = std::env::args().nth(1).unwrap_or_default();
    let befehl = match befehl.as_str() {
        "migrate" => "migrieren",
        "rollback" => "zuruecknehmen",
        "export-journal" => "journal-export",
        "calculate-prices" => "preise-berechnen",
        "price-deadlines" => "preisfristen",
        "expire-reservations" => "reservierungen-ablaufen",
        "expire-orders" => "bestellungen-ablaufen",
        "check-evidence" => "nachweise-pruefen",
        "open-items" => "offene-punkte",
        "create-document" => "beleg-erzeugen",
        "archive-documents" => "belege-archivieren",
        "task-types" => "aufgabentypen",
        "send-tickets" => "tickets-senden",
        "receive-tickets" => "tickets-empfangen",
        "check-ticket-system" => "ticketsystem-pruefen",
        other => other,
    }
    .to_owned();
    match befehl.as_str() {
        "--version" => {
            println!("ppc-core {}", env!("CARGO_PKG_VERSION"));
            ExitCode::SUCCESS
        }
        "aufgabentypen" => {
            // Chapter 48 §2.4: the table in the plan is created from the code.
            let tabelle = ppc_aufgabe::katalog_markdown();
            if ppc_sprache::ist_englisch() {
                print!("{}", ppc_sprache::tabelle_englisch(&tabelle));
            } else {
                print!("{tabelle}");
            }
            ExitCode::SUCCESS
        }
        "migrieren"
        | "probe-mail"
        | "probe-jobs"
        | "zuruecknehmen"
        | "journal-export"
        | "preise-berechnen"
        | "preisfristen"
        | "reservierungen-ablaufen"
        | "bestellungen-ablaufen"
        | "offene-punkte"
        | "beleg-erzeugen"
        | "export-showcase"
        | "belege-archivieren"
        | "nachweise-pruefen"
        | "tickets-senden" => mit_datenbank(&befehl),
        "ticketsystem-pruefen" => tickets::pruefen(),
        "tickets-empfangen" => tickets::empfangen(),
        _ => {
            eprintln!(
                "Usage: ppc-core export-showcase | probe-mail | probe-jobs | migrate | rollback | export-journal | calculate-prices <supplier> | price-deadlines | expire-reservations | expire-orders | check-evidence | open-items | create-document <document.json> [<pdf>] | archive-documents | task-types | send-tickets | receive-tickets | check-ticket-system | --version"
            );
            ExitCode::from(2)
        }
    }
}

fn mit_datenbank(befehl: &str) -> ExitCode {
    let Ok(url) = std::env::var("PPC_DATABASE_URL") else {
        eprintln!("{}", ppc_sprache::text("PPC_DATABASE_URL fehlt"));
        return ExitCode::from(2);
    };
    let mut c = match verbindung::verbinden_aus_umgebung(&url) {
        Ok(c) => c,
        Err(e) => {
            eprintln!("{}", ppc_sprache::text(e));
            return ExitCode::from(1);
        }
    };
    // Co-author: OpenAI Codex. Project latest public fields only.
    if befehl == "export-showcase" {
        let Ok(rows)=c.query("SELECT jsonb_build_object('number',v.number,'name',v.data->>'name','maker',h.name,'group',g.path,'features',coalesce(v.data->'resolved','{}'::jsonb),'groups',(WITH RECURSIVE memberships(id) AS ((SELECT a.gruppe_id UNION SELECT group_id FROM katalog.extra_group WHERE sku=v.number UNION SELECT id FROM katalog.artikelgruppe WHERE lab_rule IS NOT NULL
 AND ((lab_rule->>'ceiling')::bigint=0 OR v.gross<=(lab_rule->>'ceiling')::bigint)
 AND (NOT (lab_rule->>'available')::boolean OR (v.data->>'quantity')::integer>0)
 AND CASE WHEN lab_rule->>'key'='' THEN true WHEN (lab_rule->>'minimum')::boolean THEN
 CASE WHEN (v.data->'resolved'->>(lab_rule->>'key')) ~ '^[0-9]{1,12}$' THEN (v.data->'resolved'->>(lab_rule->>'key'))::bigint >= (lab_rule->>'value')::bigint ELSE false END
 ELSE v.data->'resolved'->>(lab_rule->>'key')=lab_rule->>'value' END) UNION SELECT parent FROM katalog.group_parent JOIN memberships ON child=memberships.id) SELECT jsonb_agg(DISTINCT path ORDER BY path) FROM katalog.paths JOIN memberships USING(id)),'description',v.data->>'description','specs',v.data->>'specs','variant',v.data->>'variant','image',v.data->>'image','gross',v.gross)
 FROM (SELECT DISTINCT ON(number) * FROM katalog.lab_revision ORDER BY number,revision DESC) v
 JOIN katalog.artikel a ON a.artikelnummer=v.number JOIN katalog.hersteller h ON h.id=a.hersteller_id JOIN katalog.paths g ON g.id=a.gruppe_id JOIN preis.aktuell p ON p.artikelnummer=v.number
 WHERE a.hersteller_id=v.data->>'maker' AND a.gruppe_id=v.data->>'group' AND v.state='active' AND a.status='aktiv' AND p.bestellbar AND p.ust_bp=2000 AND p.brutto_cent=v.gross ORDER BY v.number",&[])else{return ExitCode::FAILURE};
        println!(
            "{}",
            serde_json::Value::Array(rows.iter().map(|r| r.get(0)).collect())
        );
        return ExitCode::SUCCESS;
    }
    if befehl == "probe-mail" {
        use ppc_db::outbox;
        if c.execute("UPDATE outbox.paper_sample SET pdf=NULL WHERE pdf IS NOT NULL AND created_at<=now()-interval '24 hours'",&[]).is_err(){return ExitCode::FAILURE}
        if c.execute("DELETE FROM outbox.preview WHERE expires_at<=now()", &[])
            .is_err()
        {
            return ExitCode::FAILURE;
        }
        for kind in [
            "capture.withdrawal",
            "capture.invoice",
            "capture.confirmation",
            "capture.correction",
            "confirmation",
            "invoice",
            "correction",
            "withdrawal",
        ] {
            let job = match outbox::claim(&mut c, &format!("lab.mail.{kind}")) {
                Ok(Some(job)) => job,
                Ok(None) => continue,
                Err(_) => return ExitCode::FAILURE,
            };
            let layout = if job.revision > 1 {
                let name = kind.trim_start_matches("capture.");
                let Ok(Some(row)) = c.query_opt(
                    "SELECT settings FROM outbox.edition WHERE scope=$1 AND revision=$2",
                    &[&name, &job.revision],
                ) else {
                    return ExitCode::FAILURE;
                };
                let Ok(v) = serde_json::from_value::<Option<ppc_docgen::lab::Layout>>(row.get(0))
                else {
                    return ExitCode::FAILURE;
                };
                v
            } else {
                None
            };
            let (receipt, pdf) = run_mail_probe(&job, kind, layout.as_ref()).unwrap_or_default();
            let fields = [
                "message_id",
                "state",
                "mail_sha256",
                "request_sha256",
                "attachment_sha256",
            ]
            .map(|k| receipt[k].as_str().unwrap_or_default());
            if fields.contains(&"") {
                let _ = outbox::finish(&mut c, &job, outbox::Outcome::Unknown);
                eprintln!(
                    "{}",
                    ppc_sprache::text("Mail probe requires reconciliation")
                );
                return ExitCode::FAILURE;
            }
            return if matches!(
                outbox::record_mail_probe(&mut c, &job, fields, pdf.as_deref()),
                Ok(true)
            ) {
                ExitCode::SUCCESS
            } else {
                ExitCode::FAILURE
            };
        }
        return ExitCode::SUCCESS;
    }
    if befehl == "probe-jobs" {
        for _ in 0..50 {
            match ppc_db::outbox::probe_once(&mut c) {
                Ok(false) => break,
                Ok(true) => {}
                Err(e) => {
                    eprintln!("{}", ppc_sprache::text(format!("Job probe failed: {e}")));
                    return ExitCode::FAILURE;
                }
            }
        }
        return ExitCode::SUCCESS;
    }
    if matches!(
        befehl,
        "preise-berechnen"
            | "preisfristen"
            | "reservierungen-ablaufen"
            | "bestellungen-ablaufen"
            | "offene-punkte"
    ) {
        return preise(&mut c, befehl);
    }
    if matches!(befehl, "beleg-erzeugen" | "belege-archivieren") {
        return belege(&mut c, befehl);
    }
    if befehl == "nachweise-pruefen" {
        return nachweise::pruefen(&mut c);
    }
    if befehl == "tickets-senden" {
        return tickets::senden(&mut c);
    }
    if befehl == "journal-export" {
        // JSON Lines auf stdout, prüfbar mit `ppc-verify kette <datei>`.
        let mut aus = std::io::BufWriter::new(std::io::stdout().lock());
        return match ppc_db::journal::export_jsonl(&mut c, 1, &mut aus) {
            Ok(n) => {
                eprintln!(
                    "{}",
                    ppc_sprache::text(format!("{n} Ereignisse exportiert"))
                );
                ExitCode::SUCCESS
            }
            Err(e) => {
                eprintln!("{}", ppc_sprache::text(e));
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
            println!("{}", ppc_sprache::text(t));
            ExitCode::SUCCESS
        }
        Err(e) => {
            eprintln!("{}", ppc_sprache::text(e));
            ExitCode::from(1)
        }
    }
}

/// Price run or time limit check (systemd timer).
fn preise(c: &mut ppc_db::postgres::Client, befehl: &str) -> ExitCode {
    use ppc_katalog::db::{self, Zeit};
    let z = Zeit::jetzt();
    let lieferant = std::env::args().nth(2);
    let ergebnis = c
        .transaction()
        .map_err(|e| e.to_string())
        .and_then(|mut tx| {
            let text = if befehl == "reservierungen-ablaufen" {
                // G-04: Time limit for reservations (systemd timer, every minute).
                let frei = ppc_lager::db::reservierungen_ablaufen(&mut tx, &z)?;
                format!("{} Reservierungen abgelaufen und frei", frei.len())
            } else if befehl == "bestellungen-ablaufen" {
                // O-91: approvals that did not come in time (systemd timer, every minute).
                let n = ppc_auftrag::fristen_ablaufen(&mut tx, &z)?;
                format!("{} Bestellungen erloschen", n.len())
            } else if befehl == "offene-punkte" {
                let tickets = ppc_aufgabe::ticket::anzeige(&mut tx)?;
                let mut lines=ppc_aufgabe::offene(&mut tx)?
                    .iter()
                    .map(|p| {
                        let mut zeile = format!(
                            "{} [{}] {} {}: {}",
                            p.nummer,
                            p.prioritaet.als_text(),
                            p.typ.als_text(),
                            p.bezug,
                            p.satz
                        );
                        if let Some(t) = tickets.get(&p.nummer) {
                            zeile.push_str(&tickets::zusatz(t));
                        }
                        zeile
                    })
                    .collect::<Vec<_>>();
                for row in tx.query("SELECT id::text,purpose,state FROM outbox.job WHERE state IN ('uncertain','failed','expired') ORDER BY created_at",&[]).map_err(|e|e.to_string())?{
                    lines.push(format!("JOB {} {} {}",row.get::<_,String>(0),row.get::<_,String>(1),row.get::<_,String>(2)));
                }
                lines.join("\n")
            } else if befehl == "preisfristen" {
                let gesperrt = db::fristen_pruefen(&mut tx, &z)?;
                format!(
                    "{} Artikel vorübergehend nicht bestellbar: {gesperrt:?}",
                    gesperrt.len()
                )
            } else {
                let l = lieferant.ok_or("Usage: ppc-core calculate-prices <supplier>")?;
                let e = db::preise_berechnen_lieferant(&mut tx, &l, &Default::default(), &z)?;
                // New supplier situation: refresh reordering proposals (Ch. 48 §3.3).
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
            println!("{}", ppc_sprache::text(t));
            ExitCode::SUCCESS
        }
        Err(e) => {
            eprintln!("{}", ppc_sprache::text(e));
            ExitCode::from(1)
        }
    }
}

/// Beleg aus einem Modell `beleg/1` (JSON, ohne Nummer) erzeugen und ablegen,
/// bzw. alle noch nicht archivierten Belegdateien in den WORM-Speicher legen
/// (`PPC_WORM_ENDPUNKT`, `PPC_WORM_REGION`, `PPC_WORM_BUCKET`,
/// `PPC_WORM_SCHLUESSEL_ID`, `PPC_WORM_GEHEIMNIS` = Datei, optional `PPC_WORM_CA`).
fn belege(c: &mut ppc_db::postgres::Client, befehl: &str) -> ExitCode {
    let ergebnis = (|| -> Result<String, String> {
        let jetzt = jiff::Timestamp::now();
        let mut tx = c.transaction().map_err(|e| e.to_string())?;
        let text = if befehl == "beleg-erzeugen" {
            let pfad = std::env::args()
                .nth(2)
                .ok_or("Usage: ppc-core create-document <document.json> [<pdf>]")?;
            let text = std::fs::read_to_string(&pfad).map_err(|e| format!("{pfad}: {e}"))?;
            let b: ppc_docgen::Beleg =
                serde_json::from_str(&text).map_err(|e| format!("{pfad}: {e}"))?;
            let a = ppc_docgen::ablage::ablegen(&mut tx, b, "ppc-core", jetzt)
                .map_err(|e| e.to_string())?;
            if let Some(ziel) = std::env::args().nth(3) {
                std::fs::write(&ziel, &a.ausgabe.pdf.inhalt).map_err(|e| format!("{ziel}: {e}"))?;
            }
            format!(
                "{} {} {}",
                a.beleg.nummer,
                a.beleg.art.journal_typ(),
                hex::encode(a.ausgabe.pdf.sha256)
            )
        } else {
            let umgebung = |n: &str| std::env::var(n).map_err(|_| format!("{n} fehlt"));
            let geheimnis_datei = umgebung("PPC_WORM_GEHEIMNIS")?;
            let geheimnis =
                std::fs::read(&geheimnis_datei).map_err(|e| format!("{geheimnis_datei}: {e}"))?;
            let zugang = ppc_worm::Zugang {
                endpunkt: umgebung("PPC_WORM_ENDPUNKT")?,
                region: std::env::var("PPC_WORM_REGION").unwrap_or_else(|_| "eu-central-1".into()),
                bucket: umgebung("PPC_WORM_BUCKET")?,
                schluessel_id: umgebung("PPC_WORM_SCHLUESSEL_ID")?,
                geheimnis: String::from_utf8_lossy(&geheimnis).trim().to_string(),
            };
            let einstellung = ppc_netz::Einstellung {
                wurzeln_pem: std::env::var("PPC_WORM_CA")
                    .ok()
                    .map(|p| std::fs::read(&p).map_err(|e| format!("PPC_WORM_CA: {e}")))
                    .transpose()?,
                zeitgrenze: None,
            };
            let agent = ppc_netz::client(&einstellung)?;
            let n = ppc_docgen::ablage::worm_ablegen(&mut tx, &agent, &zugang, jetzt)
                .map_err(|e| e.to_string())?;
            format!("{} Belegdateien im WORM-Speicher abgelegt", n.len())
        };
        tx.commit().map_err(|e| e.to_string())?;
        Ok(text)
    })();
    match ergebnis {
        Ok(t) => {
            println!("{}", ppc_sprache::text(t));
            ExitCode::SUCCESS
        }
        Err(e) => {
            eprintln!("{}", ppc_sprache::text(e));
            ExitCode::from(1)
        }
    }
}

fn run_mail_probe(
    job: &ppc_db::outbox::Claim,
    kind: &str,
    layout: Option<&ppc_docgen::lab::Layout>,
) -> Option<(serde_json::Value, Option<Vec<u8>>)> {
    use std::io::Write;
    use std::process::{Command, Stdio};
    let bin = std::env::current_exe().ok()?.parent()?.to_owned();
    let mut cmd = Command::new("/usr/bin/python3");
    let mut pdf = None;
    let template = if let Some(name) = kind.strip_prefix("capture.") {
        pdf = Some(ppc_docgen::lab::sample(name, job.id, layout)?);
        cmd = Command::new("/usr/bin/unshare");
        cmd.args(["-Urnpf", "--kill-child", "/usr/bin/python3", "-I"])
            .arg(bin.join("mail_capture.py"))
            .stdin(Stdio::piped());
        name
    } else {
        cmd.arg("-I").arg(bin.join("mail_probe.py"));
        kind
    };
    cmd.env_clear()
        .env("HOME", std::env::var_os("HOME")?)
        .args([&job.id.to_string(), template, &job.revision.to_string()]);
    if let Some(file) = &pdf {
        cmd.arg(hex::encode(file.sha256));
    }
    let mut child = cmd.stdout(Stdio::piped()).spawn().ok()?;
    // Only the receipt goes to stdout. Never pass document bytes on the command line.
    if let Some(file) = &pdf {
        let written = child.stdin.take()?.write_all(&file.inhalt);
        if written.is_err() {
            let _ = child.wait();
            return None;
        }
    }
    let result = child.wait_with_output().ok()?;
    if !result.status.success() {
        return None;
    }
    let receipt: serde_json::Value = serde_json::from_slice(&result.stdout).ok()?;
    if let Some(file) = &pdf
        && (receipt["attachment_sha256"] != hex::encode(file.sha256) || receipt["state"] != "sent")
    {
        return None;
    }
    Some((receipt, pdf.map(|f| f.inhalt)))
}
