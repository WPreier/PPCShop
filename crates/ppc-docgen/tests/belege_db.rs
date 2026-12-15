//! Datenbanktests der Belegablage (Migration 0009; BEL-01, BEL-02).
//!
//! Wie `ppc-lager/tests/lager_db.rs`: brauchen `PPC_TEST_DATABASE_URL`
//! (Superuser), sonst übersprungen; mit `PPC_DB_PFLICHT=1` Pflicht.

#![allow(clippy::unwrap_used)]

use jiff::Timestamp;
use postgres::{Client, NoTls, Transaction};
use ppc_db::migration;
use ppc_docgen::ablage;
use ppc_docgen::modell::{Art, Beleg};
use ppc_docgen::{Fehler, beispiel};
use sha2::{Digest, Sha256};
use uuid::Uuid;

struct TestDb {
    admin_url: String,
    name: String,
    cfg: postgres::Config,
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
            cfg,
            client,
        })
    }

    fn als<T>(&mut self, rolle: &str, f: impl FnOnce(&mut Transaction<'_>) -> T) -> T {
        let mut tx = self.client.transaction().unwrap();
        tx.batch_execute(&format!("SET LOCAL ROLE {rolle}"))
            .unwrap();
        let r = f(&mut tx);
        tx.commit().unwrap();
        r
    }

    fn zahl(&mut self, sql: &str) -> i64 {
        self.client.query_one(sql, &[]).unwrap().get(0)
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

fn jetzt() -> Timestamp {
    "2027-01-15T09:00:00Z".parse().unwrap()
}

fn ablegen(d: &mut TestDb, b: Beleg) -> Result<ablage::Abgelegt, Fehler> {
    d.als("ppc_core", |tx| ablage::ablegen(tx, b, "test", jetzt()))
}

#[test]
fn bel_02_rechnung_abgelegt_mit_hash_im_journal() {
    let mut d = db!();
    let a = ablegen(&mut d, beispiel::rechnung()).unwrap();
    assert_eq!(a.beleg.nummer, "RE-2027-000001");
    let r = d
        .client
        .query_one(
            "SELECT b.art, b.zahlungsreferenz, b.brutto_cent, b.pdf_sha256, b.vorlage,
                    e.event_type, e.doc_sha256, e.geschaefts_ref,
                    (SELECT count(*) FROM beleg.datei x WHERE x.nummer = b.nummer)
               FROM beleg.beleg b JOIN journal.ereignis e ON e.event_id = b.event_id",
            &[],
        )
        .unwrap();
    assert_eq!(r.get::<_, String>(0), "rechnung");
    assert_eq!(r.get::<_, String>(1), "9382692027000001");
    assert_eq!(r.get::<_, i64>(2), a.ausgabe.summen.brutto);
    let sha: Vec<u8> = r.get(3);
    assert_eq!(sha, a.ausgabe.pdf.sha256);
    assert_eq!(sha, Sha256::digest(&a.ausgabe.pdf.inhalt).to_vec());
    assert_eq!(r.get::<_, String>(4), a.ausgabe.vorlage);
    assert_eq!(r.get::<_, String>(5), "RECHNUNG_ERSTELLT");
    assert_eq!(r.get::<_, Vec<Vec<u8>>>(6), vec![sha.clone()]);
    assert_eq!(r.get::<_, String>(7), "RE-2027-000001");
    assert_eq!(r.get::<_, i64>(8), 3, "PDF und zwei E-Rechnungen");
    let lesbar: i64 = d.als("ppc_verify", |tx| {
        tx.query_one(
            "SELECT count(*) FROM beleg.beleg JOIN beleg.datei USING (nummer)",
            &[],
        )
        .unwrap()
        .get(0)
    });
    assert_eq!(lesbar, 3, "ppc_verify darf lesen");
    assert!(d.als("ppc_core", |tx| {
        ablage::nachpruefen(tx, "RE-2027-000001").unwrap()
    }));
    let pdf = d.als("ppc_core", |tx| {
        ablage::pdf_lesen(tx, "RE-2027-000001").unwrap()
    });
    assert_eq!(pdf.unwrap(), a.ausgabe.pdf.inhalt);
    // Gespeichertes Modell erzeugt dasselbe PDF (Byte für Byte).
    let modell: serde_json::Value = d
        .client
        .query_one("SELECT modell FROM beleg.beleg", &[])
        .unwrap()
        .get(0);
    let b: Beleg = serde_json::from_value(modell).unwrap();
    assert_eq!(
        ppc_docgen::erzeugen(&b).unwrap().pdf.sha256,
        a.ausgabe.pdf.sha256
    );
}

#[test]
fn belege_sind_unveraenderlich() {
    let mut d = db!();
    ablegen(&mut d, beispiel::rechnung()).unwrap();
    for sql in [
        "UPDATE beleg.beleg SET kunde = 'x'",
        "DELETE FROM beleg.beleg",
        "UPDATE beleg.datei SET mime = 'text/xml'",
        "DELETE FROM beleg.datei",
        "TRUNCATE beleg.datei CASCADE",
    ] {
        for rolle in ["ppc_core", "postgres"] {
            let mut tx = d.client.transaction().unwrap();
            if rolle != "postgres" {
                tx.batch_execute(&format!("SET LOCAL ROLE {rolle}"))
                    .unwrap();
            }
            assert!(
                tx.batch_execute(sql).is_err(),
                "{rolle}: {sql} muss scheitern"
            );
        }
    }
    // Falscher Hash, PDF mit fremdem Hash, falsche Zahlungsreferenz: abgelehnt.
    let mut tx = d.client.transaction().unwrap();
    tx.batch_execute("SET LOCAL ROLE ppc_core").unwrap();
    assert!(
        tx.execute(
            "INSERT INTO beleg.datei VALUES ('RE-2027-000001', 'x.xml', 'text/xml', $1, 'abc', false)",
            &[&vec![0u8; 32]],
        )
        .is_err()
    );
    drop(tx);
    let mut tx = d.client.transaction().unwrap();
    let inhalt = b"%PDF-falsch".to_vec();
    let h = Sha256::digest(&inhalt).to_vec();
    assert!(
        tx.execute(
            "INSERT INTO beleg.datei VALUES ('RE-2027-000001', 'RE-2027-000001b.pdf', 'application/pdf', $1, $2, false)",
            &[&h, &inhalt],
        )
        .is_err()
    );
    drop(tx);
    let mut tx = d.client.transaction().unwrap();
    let e = tx
        .execute(
            "INSERT INTO beleg.beleg (nummer, art, datum, zahlungsreferenz, netto_cent, steuer_cent,
                 brutto_cent, zahlbar_cent, waehrung, modell_fassung, modell, modell_sha256, vorlage,
                 pdf_sha256, event_id, erstellt, erstellt_von)
             VALUES ('RE-2027-000002', 'rechnung', '2027-01-15', '9382692027000001', 1, 0, 1, 1,
                 'EUR', 'beleg/1', '{\"nummer\":\"RE-2027-000002\",\"modell\":\"beleg/1\"}',
                 $1, 'beleg-1@000000000000', $1, gen_random_uuid(), now(), 'test')",
            &[&vec![1u8; 32]],
        )
        .unwrap_err();
    assert!(
        e.to_string().contains("Zahlungsreferenz") || format!("{e:?}").contains("Zahlungsreferenz")
    );
}

#[test]
fn pflichtmangel_verbraucht_keine_nummer() {
    let mut d = db!();
    let mut b = beispiel::rechnung();
    b.verkaeufer.partei.uid = None;
    assert!(matches!(ablegen(&mut d, b), Err(Fehler::Pflicht(_))));
    // Zurückgerollte Transaktion: Nummer wieder frei.
    {
        let mut tx = d.client.transaction().unwrap();
        tx.batch_execute("SET LOCAL ROLE ppc_core").unwrap();
        let a = ablage::ablegen(&mut tx, beispiel::rechnung(), "test", jetzt()).unwrap();
        assert_eq!(a.beleg.nummer, "RE-2027-000001");
        tx.rollback().unwrap();
    }
    let a = ablegen(&mut d, beispiel::rechnung()).unwrap();
    assert_eq!(a.beleg.nummer, "RE-2027-000001", "lückenlos");
    assert_eq!(d.zahl("SELECT count(*) FROM beleg.beleg"), 1);
}

#[test]
fn bel_01_parallele_rechnungen_lueckenlos_und_eindeutig() {
    let mut d = db!();
    let n = 50;
    let cfg = d.cfg.clone();
    let faeden: Vec<_> = (0..n)
        .map(|_| {
            let cfg = cfg.clone();
            std::thread::spawn(move || {
                let mut c = cfg.connect(NoTls).unwrap();
                let mut tx = c.transaction().unwrap();
                tx.batch_execute("SET LOCAL ROLE ppc_core").unwrap();
                let a =
                    ablage::ablegen(&mut tx, beispiel::rechnung_privat(), "test", jetzt()).unwrap();
                tx.commit().unwrap();
                a.beleg.nummer
            })
        })
        .collect();
    let mut nummern: Vec<String> = faeden.into_iter().map(|f| f.join().unwrap()).collect();
    nummern.sort();
    let erwartet: Vec<String> = (1..=n).map(|i| format!("RE-2027-{i:06}")).collect();
    assert_eq!(nummern, erwartet);
    assert_eq!(
        d.zahl("SELECT count(DISTINCT pdf_sha256) FROM beleg.beleg"),
        i64::from(n),
        "jede Rechnung ein eigenes PDF"
    );
    assert_eq!(
        d.zahl("SELECT count(*) FROM journal.ereignis WHERE event_type = 'RECHNUNG_ERSTELLT'"),
        i64::from(n)
    );
}

#[test]
fn alle_belegarten_mit_eigenem_ereignis() {
    let mut d = db!();
    let re = ablegen(&mut d, beispiel::rechnung()).unwrap();
    let au = ablegen(&mut d, beispiel::auftragsbestaetigung()).unwrap();
    let nr_re = re.beleg.nummer.clone();
    for b in [
        beispiel::gutschrift(&nr_re),
        beispiel::lieferschein(&au.beleg.nummer),
        beispiel::angebot(),
        beispiel::mahnung(&nr_re),
    ] {
        ablegen(&mut d, b).unwrap();
    }
    let zeilen = d
        .client
        .query(
            "SELECT b.nummer, b.art, e.event_type, cardinality(b.bezug)
               FROM beleg.beleg b JOIN journal.ereignis e ON e.event_id = b.event_id
              ORDER BY e.seq",
            &[],
        )
        .unwrap();
    let ist: Vec<(String, String, String)> = zeilen
        .iter()
        .map(|r| (r.get(0), r.get(1), r.get(2)))
        .collect();
    let soll = [
        ("RE-2027-000001", "rechnung", "RECHNUNG_ERSTELLT"),
        (
            "AU-2027-000001",
            "auftragsbestaetigung",
            "AUFTRAGSBESTAETIGUNG_ERSTELLT",
        ),
        ("GU-2027-000001", "gutschrift", "GUTSCHRIFT_ERSTELLT"),
        ("LS-2027-000001", "lieferschein", "LIEFERSCHEIN_ERSTELLT"),
        ("AN-2027-000001", "angebot", "ANGEBOT_ERSTELLT"),
        ("MA-2027-000001", "mahnung", "MAHNUNG_ERSTELLT"),
    ];
    assert_eq!(
        ist,
        soll.map(|(a, b, c)| (a.to_string(), b.to_string(), c.to_string()))
    );
    // Gutschrift: Bezug gespeichert, E-Rechnung als CreditMemo/381.
    let xml: Vec<u8> = d
        .client
        .query_one(
            "SELECT inhalt FROM beleg.datei WHERE nummer = 'GU-2027-000001' AND name = 'ebinterface.xml'",
            &[],
        )
        .unwrap()
        .get(0);
    assert!(
        String::from_utf8(xml)
            .unwrap()
            .contains("DocumentType=\"CreditMemo\"")
    );
    assert_eq!(
        d.zahl("SELECT count(*) FROM beleg.datei WHERE nummer IN ('LS-2027-000001', 'AN-2027-000001', 'MA-2027-000001', 'AU-2027-000001')"),
        4,
        "nur das PDF"
    );
    // Journal ist danach in sich stimmig (Kette, Beleg-Hashes).
    let mut aus = Vec::new();
    ppc_db::journal::export_jsonl(&mut d.client, 1, &mut aus).unwrap();
    let text = String::from_utf8(aus).unwrap();
    assert_eq!(text.lines().filter(|l| l.contains("_ERSTELLT")).count(), 6);
    let _ = Art::ALLE;
}
