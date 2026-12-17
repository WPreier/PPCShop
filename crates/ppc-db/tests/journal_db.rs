// Co-Autor: OpenAI Codex
//! Datenbanktests für das Journal (JOU-01, JOU-02, JOU-04, Hash-Vektoren in SQL).
//!
//! Brauchen eine PostgreSQL-Instanz (ab 16) und einen Superuser-Zugang in
//! `PPC_TEST_DATABASE_URL`, z. B. über `ci/db-test.sh`. Ohne die Variable werden
//! die Tests übersprungen, in der CI (`PPC_DB_PFLICHT=1`) schlagen sie fehl.
//! Jeder Test legt eine eigene, frische Datenbank an und löscht sie danach.

#![allow(clippy::unwrap_used)]

use postgres::{Client, NoTls};
use ppc_db::journal::{self, Antrag};
use ppc_db::{migration, protokoll};
use ppc_journal::kanon;
use ppc_journal::kette;
use serde_json::json;
use uuid::Uuid;

struct TestDb {
    admin_url: String,
    name: String,
    client: Client,
}

impl TestDb {
    fn neu() -> Option<Self> {
        let Ok(url) = std::env::var("PPC_TEST_DATABASE_URL") else {
            assert!(
                std::env::var("PPC_DB_PFLICHT").is_err(),
                "PPC_DB_PFLICHT gesetzt, aber PPC_TEST_DATABASE_URL fehlt"
            );
            eprintln!("übersprungen: PPC_TEST_DATABASE_URL nicht gesetzt");
            return None;
        };
        let name = format!("ppc_test_{}", Uuid::new_v4().simple());
        let mut admin = Client::connect(&url, NoTls).expect("Verbindung zur Test-Datenbank");
        admin
            .batch_execute(&format!("CREATE DATABASE {name}"))
            .unwrap();
        let mut cfg: postgres::Config = url.parse().unwrap();
        cfg.dbname(&name);
        let mut client = cfg.connect(NoTls).unwrap();
        migration::migrieren(&mut client).expect("Migration");
        Some(Self {
            admin_url: url,
            name,
            client,
        })
    }
}

impl Drop for TestDb {
    fn drop(&mut self) {
        if let Ok(mut admin) = Client::connect(&self.admin_url, NoTls) {
            let _ = admin.batch_execute(&format!(
                "DROP DATABASE IF EXISTS {} WITH (FORCE)",
                self.name
            ));
        }
    }
}

macro_rules! db {
    () => {
        match TestDb::neu() {
            Some(d) => d,
            None => return,
        }
    };
}

fn antrag(typ: &str, referenz: &str, inhalt: serde_json::Value) -> Antrag {
    Antrag {
        event_id: Uuid::new_v4(),
        typ: typ.into(),
        schema_version: 1,
        business_date: jiff::civil::date(2027, 1, 4),
        actor: "test".into(),
        payload_kanon: kanon::kanonisch(&inhalt).unwrap(),
        geschaefts_ref: referenz.into(),
        vorgang_id: None,
        refs_event_id: None,
        doc_sha256: Vec::new(),
    }
}

/// Bucht als Anwendungsrolle ppc_core (SET ROLE nimmt die Superuser-Rechte weg).
fn als_core_buchen(c: &mut Client, a: &Antrag) -> Result<journal::Gebucht, postgres::Error> {
    let mut tx = c.transaction()?;
    tx.batch_execute("SET LOCAL ROLE ppc_core")?;
    let g = journal::buchen(&mut tx, a)?;
    tx.commit()?;
    Ok(g)
}

fn fehlertext(e: &postgres::Error) -> String {
    e.as_db_error()
        .map(|d| d.message().to_string())
        .unwrap_or_else(|| e.to_string())
}

#[test]
fn migration_ist_wiederholbar_und_protokolliert() {
    let mut d = db!();
    let lauf = migration::migrieren(&mut d.client).unwrap();
    assert!(lauf.angewendet.is_empty());
    assert_eq!(lauf.schon_da, vec![1, 2, 3, 4, 5, 6, 7, 8, 9, 10]);
    let n: i64 = d
        .client
        .query_one("SELECT count(*) FROM journal.typ", &[])
        .unwrap()
        .get(0);
    assert!(n >= 100, "Typenverzeichnis vollständig ({n})");
}

#[test]
fn veraenderte_migration_wird_erkannt() {
    let mut d = db!();
    let mut liste = migration::MIGRATIONEN.to_vec();
    liste[0].vorwaerts = "SELECT 1;";
    let f = migration::migrieren_mit(&mut d.client, &liste).unwrap_err();
    assert!(
        matches!(f, migration::MigrationsFehler::Veraendert { nummer: 1, .. }),
        "{f}"
    );
}

#[test]
fn hash_vektoren_in_sql() {
    let mut d = db!();
    let text = include_str!("../../../journal/vektoren-v1.json");
    let datei: ppc_journal::vektoren::Vektordatei = serde_json::from_str(text).unwrap();
    for v in &datei.ereignisse {
        let prev = hex::decode(&v.prev_hash).unwrap();
        let seq = v.seq as i64;
        let schema = v.schema_version as i16;
        let h: Vec<u8> = d
            .client
            .query_one(
                "SELECT journal.hash_v1($1, $2, $3, $4, $5, $6, $7, $8)",
                &[
                    &seq,
                    &v.event_id,
                    &prev,
                    &v.typ,
                    &schema,
                    &v.zeitpunkt_us,
                    &v.geschaefts_ref,
                    &v.payload_kanon.as_bytes(),
                ],
            )
            .unwrap()
            .get(0);
        assert_eq!(hex::encode(h), v.hash, "seq {}", v.seq);
    }
}

#[test]
fn buchen_ergibt_pruefbare_kette() {
    let mut d = db!();
    let mut ids = Vec::new();
    for i in 0..5 {
        let a = antrag("KUNDE_ANGELEGT", "", json!({"kunde": format!("K-{i:06}")}));
        let g = als_core_buchen(&mut d.client, &a).unwrap();
        assert_eq!(g.seq, i + 1);
        assert!(g.neu);
        ids.push(a.event_id);
    }
    let gelesen = journal::lesen(&mut d.client, 1).unwrap();
    assert_eq!(gelesen.len(), 5);
    // Rust-Umsetzung rechnet denselben Hash wie SQL.
    kette::pruefen_ganz(&gelesen).unwrap();
    // ppc-verify (getrennter Code) ebenso.
    let zeilen: Vec<ppc_verify::Zeile> = gelesen.iter().map(zeile).collect();
    let b = ppc_verify::kette_pruefen(&zeilen).unwrap();
    assert_eq!(b.letzte_seq, 5);

    // Export als JSON Lines, so wie ihn `ppc-verify kette` liest.
    let mut aus = Vec::new();
    assert_eq!(
        journal::export_jsonl(&mut d.client, 1, &mut aus).unwrap(),
        5
    );
    let exportiert = ppc_verify::jsonl_lesen(std::str::from_utf8(&aus).unwrap()).unwrap();
    assert_eq!(ppc_verify::kette_pruefen(&exportiert).unwrap(), b);
}

#[test]
fn wiederholung_erzeugt_kein_zweites_ereignis() {
    let mut d = db!();
    let a = antrag("KUNDE_ANGELEGT", "", json!({"kunde": "K-000001"}));
    let g1 = als_core_buchen(&mut d.client, &a).unwrap();
    let g2 = als_core_buchen(&mut d.client, &a).unwrap();
    assert_eq!(g1.seq, g2.seq);
    assert!(!g2.neu);
    let mut anders = a.clone();
    anders.payload_kanon = kanon::kanonisch(&json!({"kunde": "K-000002"})).unwrap();
    let f = als_core_buchen(&mut d.client, &anders).unwrap_err();
    assert!(fehlertext(&f).contains("anderem Inhalt"), "{f}");
}

#[test]
fn journal_scheitert_also_scheitert_der_vorgang() {
    // O-79: Vorgang und Journal in derselben Transaktion.
    let mut d = db!();
    d.client
        .batch_execute("CREATE TABLE public.auftrag (nr text PRIMARY KEY); GRANT INSERT, SELECT ON public.auftrag TO ppc_core;")
        .unwrap();
    let mut tx = d.client.transaction().unwrap();
    tx.batch_execute("SET LOCAL ROLE ppc_core").unwrap();
    tx.execute("INSERT INTO public.auftrag VALUES ('AU-1')", &[])
        .unwrap();
    let mut a = antrag("GIBT_ES_NICHT", "AU-1", json!({}));
    a.typ = "GIBT_ES_NICHT".into();
    assert!(journal::buchen(&mut tx, &a).is_err());
    drop(tx); // Rollback
    let n: i64 = d
        .client
        .query_one("SELECT count(*) FROM public.auftrag", &[])
        .unwrap()
        .get(0);
    assert_eq!(n, 0, "Auftrag ohne Journal darf es nicht geben");
}

#[test]
fn pruefungen_in_buchen() {
    let mut d = db!();
    let mut a = antrag("KUNDE_ANGELEGT", "", json!({"a": "1"}));
    a.schema_version = 2;
    assert!(
        fehlertext(&als_core_buchen(&mut d.client, &a).unwrap_err()).contains("Schema-Version")
    );
    let a = antrag("STORNO", "RE-1", json!({}));
    assert!(fehlertext(&als_core_buchen(&mut d.client, &a).unwrap_err()).contains("Verweis"));
    let mut a = antrag("KUNDE_ANGELEGT", "", json!({}));
    a.payload_kanon = b"[1,2]".to_vec();
    assert!(fehlertext(&als_core_buchen(&mut d.client, &a).unwrap_err()).contains("JSON-Objekt"));
}

#[test]
fn jou_01_anwendungsrollen_koennen_nichts_aendern() {
    let mut d = db!();
    let a = antrag("KUNDE_ANGELEGT", "", json!({"kunde": "K-000001"}));
    als_core_buchen(&mut d.client, &a).unwrap();

    for (rolle, sql) in [
        ("ppc_core", "UPDATE journal.ereignis SET actor = 'x'"),
        ("ppc_core", "DELETE FROM journal.ereignis"),
        (
            "ppc_core",
            "INSERT INTO journal.ereignis SELECT * FROM journal.ereignis",
        ),
        ("ppc_ledger", "UPDATE journal.ereignis SET actor = 'x'"),
        ("ppc_ledger", "DELETE FROM journal.ereignis"),
        ("ppc_verify", "UPDATE journal.ereignis SET actor = 'x'"),
        ("ppc_core", "UPDATE journal.typ SET nur_information = true"),
    ] {
        let mut tx = d.client.transaction().unwrap();
        tx.batch_execute(&format!("SET LOCAL ROLE {rolle}"))
            .unwrap();
        let e = tx.batch_execute(sql).unwrap_err();
        assert_eq!(
            e.code(),
            Some(&postgres::error::SqlState::INSUFFICIENT_PRIVILEGE),
            "{rolle}: {sql}: {e}"
        );
    }
    // Auch der Superuser scheitert am Trigger.
    for sql in [
        "UPDATE journal.ereignis SET actor = 'x'",
        "DELETE FROM journal.ereignis",
        "TRUNCATE journal.ereignis",
    ] {
        let e = d.client.batch_execute(sql).unwrap_err();
        assert!(fehlertext(&e).contains("unveränderlich"), "{sql}: {e}");
    }
}

#[test]
fn struktur_nur_in_migration_aenderbar() {
    let mut d = db!();
    for sql in [
        "ALTER TABLE journal.ereignis ADD COLUMN x int",
        "CREATE TABLE journal.neu (a int)",
        "DROP TRIGGER kein_update ON journal.ereignis",
        "DROP FUNCTION schutz.unveraenderlich() CASCADE",
        "DROP SCHEMA journal CASCADE",
    ] {
        let e = d.client.batch_execute(sql).unwrap_err();
        assert!(
            fehlertext(&e).contains("nur in protokollierter Migration"),
            "{sql}: {e}"
        );
    }
}

#[test]
fn jou_02_direkte_aenderung_wird_von_ppc_verify_gemeldet() {
    let mut d = db!();
    for i in 0..4 {
        let a = antrag(
            "ZAHLUNG_EINGEGANGEN",
            "RE-1",
            json!({"cent": format!("{}", 1000 + i)}),
        );
        als_core_buchen(&mut d.client, &a).unwrap();
    }
    // Ein Superuser umgeht die Trigger (Grenze von Ebene 1, Kap. 06).
    d.client
        .batch_execute(
            "SET session_replication_role = replica;
             UPDATE journal.ereignis SET payload_kanon = convert_to('{\"cent\":\"9999\"}', 'UTF8') WHERE seq = 3;
             SET session_replication_role = origin;",
        )
        .unwrap();
    let gelesen = journal::lesen(&mut d.client, 1).unwrap();
    let bruch = kette::pruefen_ganz(&gelesen).unwrap_err();
    assert_eq!(bruch.seq, 3);
    let zeilen: Vec<ppc_verify::Zeile> = gelesen.iter().map(zeile).collect();
    assert_eq!(ppc_verify::kette_pruefen(&zeilen).unwrap_err().seq, 3);
}

#[test]
fn jou_04_storno_mit_verweis_original_bleibt() {
    let mut d = db!();
    let rechnung = antrag(
        "RECHNUNG_ERSTELLT",
        "RE-2027-0001",
        json!({"brutto_cent": "12000"}),
    );
    als_core_buchen(&mut d.client, &rechnung).unwrap();
    let mut storno = antrag("STORNO", "RE-2027-0001", json!({"grund": "Tippfehler"}));
    storno.refs_event_id = Some(rechnung.event_id);
    als_core_buchen(&mut d.client, &storno).unwrap();
    let zeilen = d
        .client
        .query(
            "SELECT event_type, refs_event_id FROM journal.ereignis ORDER BY seq",
            &[],
        )
        .unwrap();
    assert_eq!(zeilen.len(), 2);
    assert_eq!(zeilen[0].get::<_, String>(0), "RECHNUNG_ERSTELLT");
    assert_eq!(zeilen[1].get::<_, Option<Uuid>>(1), Some(rechnung.event_id));
    // Verweis auf ein nicht vorhandenes Ereignis scheitert.
    let mut falsch = antrag("STORNO", "RE-X", json!({}));
    falsch.refs_event_id = Some(Uuid::new_v4());
    assert!(als_core_buchen(&mut d.client, &falsch).is_err());
}

#[test]
fn rueckwaertsskript_nur_bei_leerem_journal() {
    let mut d = db!();
    let a = antrag("KUNDE_ANGELEGT", "", json!({"kunde": "K-1"}));
    als_core_buchen(&mut d.client, &a).unwrap();
    // 0010 bis 0002 sind leer und gehen zurück, 0001 nicht, weil das Journal Ereignisse hat.
    assert_eq!(migration::zuruecknehmen(&mut d.client).unwrap(), 10);
    assert_eq!(migration::zuruecknehmen(&mut d.client).unwrap(), 9);
    assert_eq!(migration::zuruecknehmen(&mut d.client).unwrap(), 8);
    assert_eq!(migration::zuruecknehmen(&mut d.client).unwrap(), 7);
    assert_eq!(migration::zuruecknehmen(&mut d.client).unwrap(), 6);
    assert_eq!(migration::zuruecknehmen(&mut d.client).unwrap(), 5);
    assert_eq!(migration::zuruecknehmen(&mut d.client).unwrap(), 4);
    assert_eq!(migration::zuruecknehmen(&mut d.client).unwrap(), 3);
    assert_eq!(migration::zuruecknehmen(&mut d.client).unwrap(), 2);
    let e = migration::zuruecknehmen(&mut d.client).unwrap_err();
    assert!(e.to_string().contains("Rückbau von 0001 verweigert"), "{e}");

    // Leere Datenbank: Rückbau und erneutes Anwenden gelingen (REL-Regel Kap. 36).
    let mut leer = db!();
    assert_eq!(migration::zuruecknehmen(&mut leer.client).unwrap(), 10);
    assert_eq!(migration::zuruecknehmen(&mut leer.client).unwrap(), 9);
    assert_eq!(migration::zuruecknehmen(&mut leer.client).unwrap(), 8);
    assert_eq!(migration::zuruecknehmen(&mut leer.client).unwrap(), 7);
    assert_eq!(migration::zuruecknehmen(&mut leer.client).unwrap(), 6);
    assert_eq!(migration::zuruecknehmen(&mut leer.client).unwrap(), 5);
    assert_eq!(migration::zuruecknehmen(&mut leer.client).unwrap(), 4);
    assert_eq!(migration::zuruecknehmen(&mut leer.client).unwrap(), 3);
    assert_eq!(migration::zuruecknehmen(&mut leer.client).unwrap(), 2);
    assert_eq!(migration::zuruecknehmen(&mut leer.client).unwrap(), 1);
    let n: i64 = leer
        .client
        .query_one(
            "SELECT count(*) FROM pg_namespace WHERE nspname IN ('journal','schutz')",
            &[],
        )
        .unwrap()
        .get(0);
    assert_eq!(n, 0);
    assert_eq!(
        migration::migrieren(&mut leer.client).unwrap().angewendet,
        vec![1, 2, 3, 4, 5, 6, 7, 8, 9, 10]
    );
}

#[test]
fn compliance_ereignisse_aus_cradipa() {
    let mut d = db!();
    // Echte Nutzlast aus ppc-cradipa (SD-04): kanonisch, ohne Gleitkomma.
    let b = ppc_cradipa::journal::compliance_geprueft(
        "4043619838691",
        &"ab".repeat(32),
        "AT",
        &ppc_cradipa::antworten::Entscheidung {
            engine_id: "regorus-0.15".into(),
            policy_pack_version: "eu-core-2026.12".into(),
            overall: ppc_cradipa::antworten::Ampel::Yellow,
            findings: vec![],
        },
    )
    .unwrap();
    let a = Antrag {
        event_id: b.event_id,
        typ: b.typ.into(),
        schema_version: b.schema_version,
        business_date: jiff::civil::date(2027, 1, 4),
        actor: "ppc-cradipa".into(),
        payload_kanon: b.payload_kanon.clone(),
        geschaefts_ref: b.geschaefts_ref.clone(),
        vorgang_id: None,
        refs_event_id: None,
        doc_sha256: b.doc_sha256.clone(),
    };
    let g = als_core_buchen(&mut d.client, &a).unwrap();
    assert!(g.neu);
    // Gleicher Nachweis noch einmal: kein zweites Ereignis.
    assert!(!als_core_buchen(&mut d.client, &a).unwrap().neu);
    // Mit Ereignissen dieser Typen verweigert 0006 den Rückbau (0010 bis 0007 sind leer).
    assert_eq!(migration::zuruecknehmen(&mut d.client).unwrap(), 10);
    assert_eq!(migration::zuruecknehmen(&mut d.client).unwrap(), 9);
    assert_eq!(migration::zuruecknehmen(&mut d.client).unwrap(), 8);
    assert_eq!(migration::zuruecknehmen(&mut d.client).unwrap(), 7);
    let e = migration::zuruecknehmen(&mut d.client).unwrap_err();
    assert!(e.to_string().contains("Rückbau von 0006 verweigert"), "{e}");
}

fn zeile(g: &kette::Gespeichert) -> ppc_verify::Zeile {
    let e = &g.ereignis;
    ppc_verify::Zeile {
        seq: e.seq,
        event_id: e.event_id.to_string(),
        prev_hash: hex::encode(e.prev_hash),
        typ: e.typ.clone(),
        schema_version: e.schema_version,
        zeitpunkt_us: e.zeitpunkt_us,
        geschaefts_ref: e.geschaefts_ref.clone(),
        payload_kanon: String::from_utf8(e.payload_kanon.clone()).unwrap(),
        hash: hex::encode(g.hash),
        doc_sha256: Vec::new(),
    }
}

fn admin(stufe: i16, b: protokoll::Bestaetigung) -> protokoll::AdminAktion {
    protokoll::AdminAktion {
        admin: "wolfgang".into(),
        stufe,
        aktion: "preis.freigeben".into(),
        grund: "Distributor-Preis +3 %".into(),
        bestaetigung: b,
        it_ticket_id: Some("IT-2027-0042".into()),
        business_date: jiff::civil::date(2027, 1, 4),
        geschaefts_ref: "ART-100".into(),
        details: json!({"artikel": "ART-100"}),
    }
}

fn admin_buchen(c: &mut Client, a: &protokoll::AdminAktion) -> Result<journal::Gebucht, String> {
    let mut tx = c.transaction().unwrap();
    tx.batch_execute("SET LOCAL ROLE ppc_core").unwrap();
    let g = protokoll::admin_aktion_buchen(&mut tx, a)?;
    tx.commit().unwrap();
    Ok(g)
}

#[test]
fn admin_aktion_mit_stufe_und_ticket() {
    use protokoll::Bestaetigung::*;
    let mut d = db!();
    let g = admin_buchen(&mut d.client, &admin(3, Passkey)).unwrap();
    assert_eq!((g.seq, g.neu), (1, true));
    let r = d
        .client
        .query_one(
            "SELECT a.stufe, a.bestaetigung, a.it_ticket_id, e.event_type, e.payload->>'ticket_id'
               FROM journal.admin_aktion a JOIN journal.ereignis e USING (event_id)",
            &[],
        )
        .unwrap();
    assert_eq!(r.get::<_, i16>(0), 3);
    assert_eq!(r.get::<_, String>(1), "passkey");
    assert_eq!(r.get::<_, String>(2), "IT-2027-0042");
    assert_eq!(r.get::<_, String>(3), "ADMIN_AKTION");
    assert_eq!(r.get::<_, String>(4), "IT-2027-0042");

    // Stufe 3 ohne Bestätigung und Stufe 4 ohne Transaktionsbestätigung scheitern,
    // und mit ihnen das Ereignis (gleiche Transaktion).
    assert!(admin_buchen(&mut d.client, &admin(3, Keine)).is_err());
    assert!(admin_buchen(&mut d.client, &admin(4, Passkey)).is_err());
    assert!(admin_buchen(&mut d.client, &admin(1, Keine)).is_err());
    let mut ungueltig = admin(2, Keine);
    ungueltig.aktion = "Preis freigeben".into();
    assert!(admin_buchen(&mut d.client, &ungueltig).is_err());
    let n: i64 = d
        .client
        .query_one("SELECT count(*) FROM journal.ereignis", &[])
        .unwrap()
        .get(0);
    assert_eq!(n, 1);
    admin_buchen(&mut d.client, &admin(4, Transaktionsbestaetigung)).unwrap();

    // Zu einem Ereignis anderen Typs gibt es keine Admin-Zeile.
    let a = antrag("KUNDE_ANGELEGT", "", json!({"kunde": "K-1"}));
    als_core_buchen(&mut d.client, &a).unwrap();
    let mut tx = d.client.transaction().unwrap();
    tx.batch_execute("SET LOCAL ROLE ppc_core").unwrap();
    let e = tx
        .execute(
            "SELECT journal.admin_aktion_ablegen($1, 'x', 2::smallint, 'a.b', 'g', 'keine', NULL)",
            &[&a.event_id],
        )
        .unwrap_err();
    assert!(fehlertext(&e).contains("kein Ereignis ADMIN_AKTION"), "{e}");
    drop(tx);

    // Unveränderlich, auch für den Superuser; ppc_core schreibt nicht direkt.
    let e = d
        .client
        .batch_execute("DELETE FROM journal.admin_aktion")
        .unwrap_err();
    assert!(format!("{e:?}").contains("unveränderlich"));
    let mut tx = d.client.transaction().unwrap();
    tx.batch_execute("SET LOCAL ROLE ppc_core").unwrap();
    assert!(
        tx.batch_execute("INSERT INTO journal.admin_aktion (event_id, admin, stufe, aktion, grund, bestaetigung) VALUES (gen_random_uuid(), 'x', 2, 'a.b', 'g', 'keine')")
            .is_err()
    );
}

/// TECH-01 · AP-10. Gleiche Journaloperation und Testdaten, einmal mit acht gemeinsam
/// belegten Webplätzen, einmal mit asynchronen Besuchern außerhalb des Pools.
#[test]
fn webpfad_vergleich() {
    use std::sync::Arc;
    use std::time::{Duration, Instant};
    use tokio::sync::Semaphore;
    let rt = tokio::runtime::Builder::new_current_thread()
        .enable_time()
        .build()
        .unwrap();
    for hybrid in [false, true] {
        let mut d = db!();
        let kern = ppc_db::webpfad::Kern::neu().unwrap();
        let mut cfg: postgres::Config = d.admin_url.parse().unwrap();
        cfg.dbname(&d.name).connect_timeout(Duration::from_secs(5))
            .options("-c lock_timeout=3000 -c statement_timeout=15000 -c idle_in_transaction_session_timeout=10000");
        let start = Instant::now();
        let mut ids = rt.block_on(async {
            let plaetze = Arc::new(Semaphore::new(8));
            let mut jobs = Vec::new();
            for i in 0..220 {
                let k = kern.clone();
                let db = cfg.clone();
                let slots = plaetze.clone();
                jobs.push(tokio::spawn(async move {
                    let lesen = i % 11 != 10;
                    let _platz = if hybrid {
                        None
                    } else {
                        Some(slots.acquire().await.unwrap())
                    };
                    if hybrid && lesen {
                        tokio::time::sleep(Duration::from_millis(2)).await;
                        return (None, start.elapsed(), Duration::ZERO);
                    }
                    k.aufruf(move || {
                        let wartezeit = start.elapsed();
                        let id = if lesen {
                            std::thread::sleep(Duration::from_millis(2));
                            None
                        } else {
                            let mut c = db.connect(NoTls).unwrap();
                            let a = antrag(
                                "BESTELLUNG_EINGEGANGEN",
                                &format!("B-{i}"),
                                json!({"nr":i}),
                            );
                            assert!(als_core_buchen(&mut c, &a).unwrap().neu);
                            Some(a.event_id)
                        };
                        (id, start.elapsed(), wartezeit)
                    })
                    .await
                    .unwrap()
                }));
            }
            let mut ids = Vec::new();
            let mut zeiten = Vec::new();
            let mut warten = Vec::new();
            for j in jobs {
                let (id, zeit, wartezeit) = j.await.unwrap();
                if let Some(id) = id {
                    ids.push(id);
                    warten.push(wartezeit);
                }
                zeiten.push(zeit);
            }
            zeiten.sort_unstable();
            warten.sort_unstable();
            eprintln!(
                "AP10 hybrid={hybrid} 200+20 in {:?}, p95={:?} p99={:?} Buchungsstart p95={:?}",
                start.elapsed(),
                zeiten[208],
                zeiten[217],
                warten[18]
            );
            ids
        });
        let daten = journal::lesen(&mut d.client, 1).unwrap();
        kette::pruefen_ganz(&daten).unwrap();
        let mut ist: Vec<_> = daten.iter().map(|e| e.ereignis.event_id).collect();
        ids.sort_unstable();
        ids.dedup();
        ist.sort_unstable();
        assert_eq!(ids.len(), 20);
        assert_eq!(ids, ist);
    }
}

// TECH-03 · Konkurrenz während einer Migration. Nach Abbruch wieder anlaufen.
#[test]
fn parallele_migration_wartet_begrenzt() {
    let mut d = db!();
    let mut cfg: postgres::Config = d.admin_url.parse().unwrap();
    cfg.dbname(&d.name)
        .options("-c lock_timeout=150 -c statement_timeout=5000");
    let mut zweiter = cfg.connect(NoTls).unwrap();
    let mut erster = d.client.transaction().unwrap();
    erster
        .execute("SELECT pg_advisory_xact_lock($1)", &[&0x5050_434D_i64])
        .unwrap();
    let Err(migration::MigrationsFehler::Datenbank(e)) = migration::migrieren(&mut zweiter) else {
        panic!("Sperrkonflikt erwartet");
    };
    assert_eq!(
        e.code(),
        Some(&postgres::error::SqlState::LOCK_NOT_AVAILABLE)
    );
    erster.rollback().unwrap();
    let lauf = migration::migrieren(&mut zweiter).unwrap();
    assert!(lauf.angewendet.is_empty());
    assert_eq!(lauf.schon_da.len(), migration::MIGRATIONEN.len());
}
