// Co-Autor: OpenAI Codex
//! TLS zur Datenbank (ShopPlan Kap. 14, ADR-30; Abnahme Woche 1:
//! "Handshake X25519MLKEM768 … zur Datenbank").
//!
//! Umgebung (setzt `ci/db-test.sh` bzw. die CI):
//! * `PPC_TEST_TLS_URL`: Adresse mit TLS (Host `localhost`)
//! * `PPC_TEST_TLS_CA`, `PPC_TEST_TLS_FREMD_CA`: Test-CA und eine fremde CA
//! * `PPC_TEST_TLS_ERWARTET`: `hybrid` (Server kann X25519MLKEM768, z. B.
//!   PostgreSQL 18 mit OpenSSL 3.5) oder `klassisch` (ältere Server)
//!
//! Fehlt `PPC_TEST_TLS_URL`, werden die Tests übersprungen, außer
//! `PPC_TLS_PFLICHT` ist gesetzt.

#![allow(clippy::unwrap_used)]

use ppc_db::verbindung::{self, Schluesselaustausch, TlsEinstellung};

struct Umgebung {
    url: String,
    ca: Vec<u8>,
    fremd_ca: Vec<u8>,
    erwartet: Schluesselaustausch,
}

fn umgebung() -> Option<Umgebung> {
    let Ok(url) = std::env::var("PPC_TEST_TLS_URL") else {
        assert!(
            std::env::var("PPC_TLS_PFLICHT").is_err(),
            "PPC_TLS_PFLICHT gesetzt, aber PPC_TEST_TLS_URL fehlt"
        );
        eprintln!("übersprungen: PPC_TEST_TLS_URL nicht gesetzt");
        return None;
    };
    let lesen = |v: &str| std::fs::read(std::env::var(v).unwrap()).unwrap();
    let erwartet = match std::env::var("PPC_TEST_TLS_ERWARTET").as_deref() {
        Ok("hybrid") => Schluesselaustausch::Hybrid,
        Ok("klassisch") => Schluesselaustausch::Klassisch,
        anders => panic!("PPC_TEST_TLS_ERWARTET muss hybrid oder klassisch sein: {anders:?}"),
    };
    Some(Umgebung {
        url,
        ca: lesen("PPC_TEST_TLS_CA"),
        fremd_ca: lesen("PPC_TEST_TLS_FREMD_CA"),
        erwartet,
    })
}

macro_rules! umgebung {
    () => {
        match umgebung() {
            Some(u) => u,
            None => return,
        }
    };
}

#[test]
fn verbindung_mit_erwartetem_schluesselaustausch() {
    let u = umgebung!();
    let vorher = verbindung::rueckfaelle();
    let (mut c, art) = verbindung::verbinden(
        &u.url,
        &TlsEinstellung {
            wurzeln_pem: u.ca.clone(),
            rueckfall_erlaubt: true,
        },
    )
    .unwrap();
    // TECH-01 · wirksame Serverfristen
    for (name, wert) in [
        ("lock_timeout", "3s"),
        ("statement_timeout", "15s"),
        ("idle_in_transaction_session_timeout", "10s"),
    ] {
        let ist: String = c
            .query_one("SELECT current_setting($1)", &[&name])
            .expect("Frist")
            .get(0);
        assert_eq!(ist, wert);
    }
    assert_eq!(art, u.erwartet);
    if art == Schluesselaustausch::Klassisch {
        assert!(
            verbindung::rueckfaelle() > vorher,
            "Rückfall muss gezählt werden"
        );
    }
    // Der Server bestätigt TLS 1.3 für genau diese Verbindung.
    let r = c
        .query_one(
            "SELECT ssl, version FROM pg_stat_ssl WHERE pid = pg_backend_pid()",
            &[],
        )
        .unwrap();
    assert!(r.get::<_, bool>(0));
    assert_eq!(r.get::<_, String>(1), "TLSv1.3");
}

#[test]
fn ohne_rueckfall_nur_hybrid() {
    let u = umgebung!();
    let ergebnis = verbindung::verbinden(
        &u.url,
        &TlsEinstellung {
            wurzeln_pem: u.ca.clone(),
            rueckfall_erlaubt: false,
        },
    );
    match u.erwartet {
        Schluesselaustausch::Hybrid => {
            assert_eq!(ergebnis.unwrap().1, Schluesselaustausch::Hybrid);
        }
        Schluesselaustausch::Klassisch => {
            assert!(
                ergebnis.is_err(),
                "Server ohne ML-KEM darf ohne Rückfall nicht gehen"
            );
        }
    }
}

#[test]
fn fremde_ca_wird_abgelehnt() {
    let u = umgebung!();
    let e = verbindung::verbinden(
        &u.url,
        &TlsEinstellung {
            wurzeln_pem: u.fremd_ca.clone(),
            rueckfall_erlaubt: true,
        },
    );
    assert!(e.is_err());
}
