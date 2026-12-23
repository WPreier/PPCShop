// Co-author: OpenAI Codex
// Co-author: OpenAI Codex
//! Database tests for the journal (JOU-01, JOU-02, JOU-04, hash vectors in SQL).
//!
//! Need a PostgreSQL instance (from 16) and a superuser access in `PPC_TEST_DATABASE_URL`, z. B.
//! über `ci/db-test.sh`. Without the variable, the tests are skipped in CI (`PPC_DB_PFLICHT=1`They
//! fail. Each test creates its own fresh database and deletes it afterwards.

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

/// Bay as application role ppc_core (SET ROLE takes away the superuser rights).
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
    assert_eq!(
        lauf.schon_da,
        vec![
            1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12, 13, 14, 15, 16, 17, 18, 19, 20, 21, 22, 23, 24,
            25
        ]
    );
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
    // Rust implementation calculates the same hash as SQL.
    kette::pruefen_ganz(&gelesen).unwrap();
    // ppc-verify (separated code) as well.
    let zeilen: Vec<ppc_verify::Zeile> = gelesen.iter().map(zeile).collect();
    let b = ppc_verify::kette_pruefen(&zeilen).unwrap();
    assert_eq!(b.letzte_seq, 5);

    // Export as JSON Lines, just like him `ppc-verify kette` read.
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
    // O-79: Process and journal in the same transaction.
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
    // The superuser also fails to trigger.
    for sql in [
        "UPDATE journal.ereignis SET actor = 'x'",
        "DELETE FROM journal.ereignis",
        // Include the referencing table so PostgreSQL exercises the immutable journal trigger.
        "TRUNCATE journal.ereignis, outbox.job, outbox.mail_probe, outbox.preview, outbox.edition, outbox.paper_sample, katalog.lab_revision, katalog.lab_customer_batch, katalog.lab_customer, katalog.lab_direct, portal.contact",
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
    // A superuser bypasses the triggers (limit of level 1, chap. 06).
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
    // Reference to an unexistent event fails.
    let mut falsch = antrag("STORNO", "RE-X", json!({}));
    falsch.refs_event_id = Some(Uuid::new_v4());
    assert!(als_core_buchen(&mut d.client, &falsch).is_err());
}

#[test]
fn rueckwaertsskript_nur_bei_leerem_journal() {
    let mut d = db!();
    let a = antrag("KUNDE_ANGELEGT", "", json!({"kunde": "K-1"}));
    als_core_buchen(&mut d.client, &a).unwrap();
    // 0010 to 0002 are empty and go back, 0001 not because the journal has events.
    assert_eq!(migration::zuruecknehmen(&mut d.client).unwrap(), 25);
    assert_eq!(migration::zuruecknehmen(&mut d.client).unwrap(), 24);
    assert_eq!(migration::zuruecknehmen(&mut d.client).unwrap(), 23);
    assert_eq!(migration::zuruecknehmen(&mut d.client).unwrap(), 22);
    assert_eq!(migration::zuruecknehmen(&mut d.client).unwrap(), 21);
    assert_eq!(migration::zuruecknehmen(&mut d.client).unwrap(), 20);
    assert_eq!(migration::zuruecknehmen(&mut d.client).unwrap(), 19);
    assert_eq!(migration::zuruecknehmen(&mut d.client).unwrap(), 18);
    assert_eq!(migration::zuruecknehmen(&mut d.client).unwrap(), 17);
    assert_eq!(migration::zuruecknehmen(&mut d.client).unwrap(), 16);
    assert_eq!(migration::zuruecknehmen(&mut d.client).unwrap(), 15);
    assert_eq!(migration::zuruecknehmen(&mut d.client).unwrap(), 14);
    assert_eq!(migration::zuruecknehmen(&mut d.client).unwrap(), 13);
    assert_eq!(migration::zuruecknehmen(&mut d.client).unwrap(), 12);
    assert_eq!(migration::zuruecknehmen(&mut d.client).unwrap(), 11);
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

    // Empty database: Reassemble and reapply (REL rule chapter 36).
    let mut leer = db!();
    assert_eq!(migration::zuruecknehmen(&mut leer.client).unwrap(), 25);
    assert_eq!(migration::zuruecknehmen(&mut leer.client).unwrap(), 24);
    assert_eq!(migration::zuruecknehmen(&mut leer.client).unwrap(), 23);
    assert_eq!(migration::zuruecknehmen(&mut leer.client).unwrap(), 22);
    assert_eq!(migration::zuruecknehmen(&mut leer.client).unwrap(), 21);
    assert_eq!(migration::zuruecknehmen(&mut leer.client).unwrap(), 20);
    assert_eq!(migration::zuruecknehmen(&mut leer.client).unwrap(), 19);
    assert_eq!(migration::zuruecknehmen(&mut leer.client).unwrap(), 18);
    assert_eq!(migration::zuruecknehmen(&mut leer.client).unwrap(), 17);
    assert_eq!(migration::zuruecknehmen(&mut leer.client).unwrap(), 16);
    assert_eq!(migration::zuruecknehmen(&mut leer.client).unwrap(), 15);
    assert_eq!(migration::zuruecknehmen(&mut leer.client).unwrap(), 14);
    assert_eq!(migration::zuruecknehmen(&mut leer.client).unwrap(), 13);
    assert_eq!(migration::zuruecknehmen(&mut leer.client).unwrap(), 12);
    assert_eq!(migration::zuruecknehmen(&mut leer.client).unwrap(), 11);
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
        vec![
            1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12, 13, 14, 15, 16, 17, 18, 19, 20, 21, 22, 23, 24,
            25
        ]
    );
}

#[test]
fn compliance_ereignisse_aus_cradipa() {
    let mut d = db!();
    // Real payload from ppc-cradipa (SD-04): canonical, without floating point.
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
    // Same proof again: no second event.
    assert!(!als_core_buchen(&mut d.client, &a).unwrap().neu);
    // With events of these types 0006 denied dismantling (0010 to 0007 are empty).
    assert_eq!(migration::zuruecknehmen(&mut d.client).unwrap(), 25);
    assert_eq!(migration::zuruecknehmen(&mut d.client).unwrap(), 24);
    assert_eq!(migration::zuruecknehmen(&mut d.client).unwrap(), 23);
    assert_eq!(migration::zuruecknehmen(&mut d.client).unwrap(), 22);
    assert_eq!(migration::zuruecknehmen(&mut d.client).unwrap(), 21);
    assert_eq!(migration::zuruecknehmen(&mut d.client).unwrap(), 20);
    assert_eq!(migration::zuruecknehmen(&mut d.client).unwrap(), 19);
    assert_eq!(migration::zuruecknehmen(&mut d.client).unwrap(), 18);
    assert_eq!(migration::zuruecknehmen(&mut d.client).unwrap(), 17);
    assert_eq!(migration::zuruecknehmen(&mut d.client).unwrap(), 16);
    assert_eq!(migration::zuruecknehmen(&mut d.client).unwrap(), 15);
    assert_eq!(migration::zuruecknehmen(&mut d.client).unwrap(), 14);
    assert_eq!(migration::zuruecknehmen(&mut d.client).unwrap(), 13);
    assert_eq!(migration::zuruecknehmen(&mut d.client).unwrap(), 12);
    assert_eq!(migration::zuruecknehmen(&mut d.client).unwrap(), 11);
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

    // Level 3 without confirmation and level 4 without confirmation of transaction fail, and with
    // them the event (same transaction).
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

    // There is no admin line to an event of another type.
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

    // Unchangeable, even for the superuser; ppc_core does not write directly.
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

/// TECH-01 · AP-10. Same journal operation and test data, once with eight jointly occupied web
/// sites, once with asynchronous visitors outside the pool.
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

// TECH-03 · Competition during migration. Start again after abort.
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

// Co-author: OpenAI Codex. JOB-01: no ghost deliveries and no duplicate effect.
#[test]
fn job_01_rollback_and_reconcile_after_lost_ack() {
    use ppc_db::outbox::{self, Outcome, PROBE};
    let mut d = db!();
    let a = antrag("KUNDE_ANGELEGT", "", json!({"kunde":"K-000001"}));
    for commit in [false, true] {
        let mut tx = d.client.transaction().unwrap();
        tx.batch_execute("SET LOCAL ROLE ppc_core").unwrap();
        journal::buchen(&mut tx, &a).unwrap();
        let id = outbox::enqueue(&mut tx, a.event_id, PROBE, 1).unwrap();
        assert_eq!(id, outbox::enqueue(&mut tx, a.event_id, PROBE, 1).unwrap());
        if commit {
            tx.commit().unwrap();
        } else {
            tx.rollback().unwrap();
            assert!(
                d.client
                    .query("SELECT id FROM outbox.job", &[])
                    .unwrap()
                    .is_empty()
            );
            assert!(
                d.client
                    .query(
                        "SELECT seq FROM journal.ereignis WHERE event_id=$1",
                        &[&a.event_id]
                    )
                    .unwrap()
                    .is_empty()
            );
        }
    }
    let mut cfg: postgres::Config = d.admin_url.parse().unwrap();
    cfg.dbname(&d.name);
    let mut worker = cfg.connect(NoTls).unwrap();
    worker.batch_execute("SET ROLE ppc_core").unwrap();
    let mut locked = d.client.transaction().unwrap();
    locked
        .query_one("SELECT id FROM outbox.job FOR UPDATE", &[])
        .unwrap();
    assert!(outbox::claim(&mut worker, PROBE).unwrap().is_none());
    locked.rollback().unwrap();
    let job = outbox::claim(&mut worker, PROBE).unwrap().unwrap();
    assert!(outbox::claim(&mut d.client, PROBE).unwrap().is_none());
    worker
        .execute(
            "INSERT INTO outbox.probe_receipt(job_id) VALUES($1)",
            &[&job.id],
        )
        .unwrap();
    d.client
        .batch_execute("UPDATE outbox.job SET lease_until=now()-interval '1 second'")
        .unwrap();
    assert!(!outbox::finish(&mut worker, &job, Outcome::Temporary).unwrap());
    assert!(!outbox::probe_once(&mut worker).unwrap());
    assert_eq!(
        d.client
            .query_one("SELECT state FROM outbox.job", &[])
            .unwrap()
            .get::<_, String>(0),
        "done"
    );
    assert_eq!(
        d.client
            .query_one("SELECT count(*) FROM outbox.probe_receipt", &[])
            .unwrap()
            .get::<_, i64>(0),
        1
    );
    assert_eq!(migration::zuruecknehmen(&mut d.client).unwrap(), 25);
    assert_eq!(migration::zuruecknehmen(&mut d.client).unwrap(), 24);
    assert_eq!(migration::zuruecknehmen(&mut d.client).unwrap(), 23);
    assert_eq!(migration::zuruecknehmen(&mut d.client).unwrap(), 22);
    assert_eq!(migration::zuruecknehmen(&mut d.client).unwrap(), 21);
    assert_eq!(migration::zuruecknehmen(&mut d.client).unwrap(), 20);
    assert_eq!(migration::zuruecknehmen(&mut d.client).unwrap(), 19);
    assert_eq!(migration::zuruecknehmen(&mut d.client).unwrap(), 18);
    assert_eq!(migration::zuruecknehmen(&mut d.client).unwrap(), 17);
    assert_eq!(migration::zuruecknehmen(&mut d.client).unwrap(), 16);
    assert_eq!(migration::zuruecknehmen(&mut d.client).unwrap(), 15);
    assert_eq!(migration::zuruecknehmen(&mut d.client).unwrap(), 14);
    assert_eq!(migration::zuruecknehmen(&mut d.client).unwrap(), 13);
    assert!(migration::zuruecknehmen(&mut d.client).is_err());
}

// JOB-02: bounded retries, failed generations, unknown outcomes and expiry.
#[test]
fn job_02_retry_budget_and_reconciliation_gate() {
    use ppc_db::outbox::{self, Outcome};
    let mut d = db!();
    let a = antrag("KUNDE_ANGELEGT", "", json!({"kunde":"K-000002"}));
    let mut tx = d.client.transaction().unwrap();
    journal::buchen(&mut tx, &a).unwrap();
    let id = outbox::enqueue(&mut tx, a.event_id, "test.send", 1).unwrap();
    let other = outbox::enqueue(&mut tx, a.event_id, "test.send", 2).unwrap();
    tx.commit().unwrap();
    assert_ne!(id, other);
    d.client
        .execute(
            "UPDATE outbox.job SET expires_at=now()-interval '1 minute' WHERE id=$1",
            &[&other],
        )
        .unwrap();
    for i in 0..5 {
        let job = outbox::claim(&mut d.client, "test.send").unwrap().unwrap();
        assert_eq!(job.id, id);
        assert!(outbox::finish(&mut d.client, &job, Outcome::Temporary).unwrap());
        assert!(outbox::claim(&mut d.client, "test.send").unwrap().is_none());
        let delay: f64 = d
            .client
            .query_one(
                "SELECT extract(epoch from next_at-now())::float8 FROM outbox.job WHERE id=$1",
                &[&id],
            )
            .unwrap()
            .get(0);
        assert!((delay - f64::from(30 << i)).abs() < 5.0);
        d.client
            .execute("UPDATE outbox.job SET next_at=now() WHERE id=$1", &[&id])
            .unwrap();
    }
    assert!(outbox::claim(&mut d.client, "test.send").unwrap().is_none());
    let mut tx = d.client.transaction().unwrap();
    assert!(!outbox::release(&mut tx, other, 0).unwrap());
    assert!(outbox::release(&mut tx, id, 0).unwrap());
    tx.commit().unwrap();
    let job = outbox::claim(&mut d.client, "test.send").unwrap().unwrap();
    assert!(outbox::finish(&mut d.client, &job, Outcome::Permanent).unwrap());
    let mut tx = d.client.transaction().unwrap();
    assert!(!outbox::release(&mut tx, id, 0).unwrap());
    assert!(outbox::release(&mut tx, id, 1).unwrap());
    tx.commit().unwrap();
    let job = outbox::claim(&mut d.client, "test.send").unwrap().unwrap();
    assert!(outbox::finish(&mut d.client, &job, Outcome::Unknown).unwrap());
    assert!(outbox::claim(&mut d.client, "test.send").unwrap().is_none());
    let mut tx = d.client.transaction().unwrap();
    assert!(!outbox::release(&mut tx, id, 2).unwrap());
}

// JOB-01: lost lease before submission, retry only after checking the receiver.
#[test]
fn job_01_crash_before_submission() {
    use ppc_db::outbox::{self, PROBE};
    let mut d = db!();
    let a = antrag("KUNDE_ANGELEGT", "", json!({"kunde":"K-000003"}));
    let mut tx = d.client.transaction().unwrap();
    journal::buchen(&mut tx, &a).unwrap();
    let id = outbox::enqueue(&mut tx, a.event_id, PROBE, 1).unwrap();
    tx.commit().unwrap();
    let stale = outbox::claim(&mut d.client, PROBE).unwrap().unwrap();
    d.client
        .batch_execute("UPDATE outbox.job SET lease_until=now()-interval '1 second'")
        .unwrap();
    assert!(!outbox::probe_once(&mut d.client).unwrap());
    assert_eq!(
        d.client
            .query_one("SELECT state FROM outbox.job", &[])
            .unwrap()
            .get::<_, String>(0),
        "queued"
    );
    d.client
        .batch_execute("UPDATE outbox.job SET next_at=now()")
        .unwrap();
    assert!(outbox::probe_once(&mut d.client).unwrap());
    assert!(!outbox::finish(&mut d.client, &stale, outbox::Outcome::Temporary).unwrap());
    assert_eq!(
        d.client
            .query_one("SELECT job_id FROM outbox.probe_receipt", &[])
            .unwrap()
            .get::<_, Uuid>(0),
        id
    );
}
