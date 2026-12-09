//! Modulwoche 2: Siegel (JOU-03 ohne WORM, JOU-05) und Nummernkreise.
//! Umgebung wie `ppc-db/tests/journal_db.rs` (über `ci/db-test.sh`).

#![allow(clippy::unwrap_used)]

use ppc_db::journal::{self, Antrag};
use ppc_db::postgres::{Client, Config, NoTls};
use ppc_db::{migration, siegel};
use ppc_journal::kanon;
use ppc_siegel::{Schluesselpaar, Zweck};
use ppc_signer::Signierer;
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
                "PPC_TEST_DATABASE_URL fehlt"
            );
            eprintln!("übersprungen: PPC_TEST_DATABASE_URL nicht gesetzt");
            return None;
        };
        let name = format!("ppc_test_{}", Uuid::new_v4().simple());
        Client::connect(&url, NoTls)
            .unwrap()
            .batch_execute(&format!("CREATE DATABASE {name}"))
            .unwrap();
        let mut cfg: Config = url.parse().unwrap();
        cfg.dbname(&name);
        let mut client = cfg.connect(NoTls).unwrap();
        migration::migrieren(&mut client).unwrap();
        Some(Self {
            admin_url: url,
            name,
            client,
        })
    }
}

impl Drop for TestDb {
    fn drop(&mut self) {
        if let Ok(mut a) = Client::connect(&self.admin_url, NoTls) {
            let _ = a.batch_execute(&format!(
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

fn buchen(c: &mut Client, typ: &str, belege: usize) {
    let a = Antrag {
        event_id: Uuid::new_v4(),
        typ: typ.into(),
        schema_version: 1,
        business_date: jiff::civil::date(2027, 1, 4),
        actor: "test".into(),
        payload_kanon: kanon::kanonisch(&json!({"n": Uuid::new_v4().to_string()})).unwrap(),
        geschaefts_ref: String::new(),
        vorgang_id: None,
        refs_event_id: None,
        doc_sha256: (0..belege).map(|i| vec![i as u8 + 1; 32]).collect(),
    };
    let mut tx = c.transaction().unwrap();
    tx.batch_execute("SET LOCAL ROLE ppc_core").unwrap();
    journal::buchen(&mut tx, &a).unwrap();
    tx.commit().unwrap();
}

fn ordner(name: &str) -> std::path::PathBuf {
    let p = std::env::temp_dir().join(format!("ppc-{name}-{}", Uuid::new_v4().simple()));
    std::fs::create_dir_all(&p).unwrap();
    p
}

fn export(c: &mut Client) -> Vec<ppc_verify::Zeile> {
    let mut aus = Vec::new();
    journal::export_jsonl(c, 1, &mut aus).unwrap();
    ppc_verify::jsonl_lesen(std::str::from_utf8(&aus).unwrap()).unwrap()
}

fn dateien_lesen(o: &std::path::Path) -> Vec<ppc_verify::siegel::Siegeldatei> {
    let mut p: Vec<_> = std::fs::read_dir(o)
        .unwrap()
        .map(|e| e.unwrap().path())
        .collect();
    p.sort();
    p.iter()
        .map(|p| serde_json::from_str(&std::fs::read_to_string(p).unwrap()).unwrap())
        .collect()
}

#[test]
fn jou_03_05_siegeln_und_ohne_shop_pruefen() {
    let mut d = db!();
    let paar = Schluesselpaar::erzeugen("journal-test-1", Zweck::Journal).unwrap();
    let oeff: ppc_verify::siegel::Schluessel =
        serde_json::from_value(serde_json::to_value(paar.oeffentlich().unwrap()).unwrap()).unwrap();
    let zustand = ordner("signer");
    let aus = ordner("siegel");
    let signierer = Signierer::neu(paar, &zustand).unwrap();
    let jetzt = jiff::Timestamp::now();

    // Leeres Journal: nichts zu siegeln.
    d.client.batch_execute("SET ROLE ppc_ledger").unwrap();
    assert!(
        ppc_ledger::siegeln(
            &mut d.client,
            &signierer,
            "journal-test-1",
            jetzt,
            Some(&aus)
        )
        .unwrap()
        .is_none()
    );
    d.client.batch_execute("RESET ROLE").unwrap();

    buchen(&mut d.client, "RECHNUNG_ERSTELLT", 2);
    buchen(&mut d.client, "KUNDE_ANGELEGT", 0);
    buchen(&mut d.client, "GUTSCHRIFT_ERSTELLT", 1);
    d.client.batch_execute("SET ROLE ppc_ledger").unwrap();
    let s1 = ppc_ledger::siegeln(
        &mut d.client,
        &signierer,
        "journal-test-1",
        jetzt,
        Some(&aus),
    )
    .unwrap()
    .unwrap();
    assert_eq!(
        (
            s1.siegel.nr,
            s1.siegel.von_seq,
            s1.siegel.bis_seq,
            s1.siegel.anzahl_belege
        ),
        (1, 1, 3, 3)
    );
    d.client.batch_execute("RESET ROLE").unwrap();

    buchen(&mut d.client, "ZAHLUNG_EINGEGANGEN", 0);
    buchen(&mut d.client, "RECHNUNG_ERSTELLT", 1);
    d.client.batch_execute("SET ROLE ppc_ledger").unwrap();
    let s2 = ppc_ledger::siegeln(
        &mut d.client,
        &signierer,
        "journal-test-1",
        jetzt,
        Some(&aus),
    )
    .unwrap()
    .unwrap();
    assert_eq!(
        (s2.siegel.nr, s2.siegel.von_seq, s2.siegel.bis_seq),
        (2, 4, 5)
    );
    d.client.batch_execute("RESET ROLE").unwrap();

    // JOU-05: nur aus den veröffentlichten Dateien, dem Export und dem öffentlichen Schlüssel.
    let dateien = dateien_lesen(&aus);
    assert_eq!(dateien.len(), 2);
    let zeilen = export(&mut d.client);
    let b = ppc_verify::siegel::pruefen(&dateien, &zeilen, std::slice::from_ref(&oeff)).unwrap();
    assert_eq!((b.anzahl, b.gesiegelt_bis_seq), (2, 5));

    // Die Siegel in der Datenbank sind dieselben wie die Dateien.
    assert_eq!(siegel::alle(&mut d.client).unwrap(), vec![s1.clone(), s2]);

    // Ein veränderter Beleg-Hash fällt über die Merkle-Wurzel auf.
    let mut falsch = zeilen.clone();
    falsch[0].doc_sha256[1] = "ff".repeat(32);
    let f =
        ppc_verify::siegel::pruefen(&dateien, &falsch, std::slice::from_ref(&oeff)).unwrap_err();
    assert!(f.text.contains("Merkle"), "{f}");

    // Ein verändertes Siegel fällt über die Signaturen auf.
    let mut d2 = dateien.clone();
    d2[0].siegel["anzahl_belege"] = json!(2);
    assert!(ppc_verify::siegel::pruefen(&d2, &zeilen, std::slice::from_ref(&oeff)).is_err());

    // Siegel sind unveränderlich, auch für den Superuser.
    let e = d
        .client
        .batch_execute("UPDATE journal.siegel SET schluessel = 'x'")
        .unwrap_err();
    assert!(format!("{e:?}").contains("unveränderlich"));

    // Ein zweites Siegel Nr. 2 oder eines ohne Anschluss lehnt die Datenbank ab.
    d.client.batch_execute("SET ROLE ppc_ledger").unwrap();
    assert!(siegel::ablegen(&mut d.client, &s1).is_err());
    d.client
        .batch_execute("RESET ROLE; SET ROLE ppc_core")
        .unwrap();
    // ppc_core darf keine Siegel ablegen.
    assert!(siegel::ablegen(&mut d.client, &s1).is_err());
    d.client.batch_execute("RESET ROLE").unwrap();

    let _ = std::fs::remove_dir_all(zustand);
    let _ = std::fs::remove_dir_all(aus);
}

#[test]
fn nummernkreise_lueckenlos() {
    let mut d = db!();
    let mut nummer = |commit: bool, kreis: &str, jahr: i32| {
        let mut tx = d.client.transaction().unwrap();
        tx.batch_execute("SET LOCAL ROLE ppc_core").unwrap();
        let n = siegel::naechste_nummer(&mut tx, kreis, jahr).unwrap();
        if commit {
            tx.commit().unwrap();
        }
        n
    };
    assert_eq!(nummer(true, "RE", 2027), "RE-2027-00001");
    // Abgebrochener Vorgang gibt die Nummer zurück: keine Lücke.
    assert_eq!(nummer(false, "RE", 2027), "RE-2027-00002");
    assert_eq!(nummer(true, "RE", 2027), "RE-2027-00002");
    assert_eq!(nummer(true, "GU", 2027), "GU-2027-00001");
    assert_eq!(nummer(true, "RE", 2028), "RE-2028-00001");

    // Unbekannter Kreis, direkte Änderung und Löschen gehen nicht.
    let mut tx = d.client.transaction().unwrap();
    tx.batch_execute("SET LOCAL ROLE ppc_core").unwrap();
    assert!(siegel::naechste_nummer(&mut tx, "XX", 2027).is_err());
    drop(tx);
    let mut tx = d.client.transaction().unwrap();
    tx.batch_execute("SET LOCAL ROLE ppc_core").unwrap();
    assert!(
        tx.batch_execute("UPDATE beleg.nummernkreis SET letzte = 1")
            .is_err()
    );
    drop(tx);
    assert!(
        d.client
            .batch_execute("DELETE FROM beleg.nummernkreis")
            .is_err()
    );
}
