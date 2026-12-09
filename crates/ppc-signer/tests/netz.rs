//! Signierdienst über das Netz: Server auf 127.0.0.1, Client wie auf der App-VM.

#![allow(clippy::unwrap_used)]

use ppc_siegel::{Schluesselpaar, Siegelkoerper, Zweck};
use ppc_signer::client::Entfernt;
use ppc_signer::dienst::{Client, Clients, Dienst};
use ppc_signer::{SiegelSignieren, Signierer};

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
        erstellt: "2027-01-05T01:15:00.000000Z".into(),
        vorgaenger,
        schluessel: "journal-netz".into(),
    }
}

#[test]
fn siegeln_ueber_das_netz() {
    let ordner = std::env::temp_dir().join(format!("ppc-signer-netz-{}", std::process::id()));
    let paar = Schluesselpaar::erzeugen("journal-netz", Zweck::Journal).unwrap();
    let oeff = paar.oeffentlich().unwrap();
    let dienst = Dienst::neu(
        vec![Signierer::neu(paar, &ordner).unwrap()],
        Clients {
            clients: vec![Client {
                id: "ppc-ledger-test".into(),
                geheimnis_hex: "5a".repeat(32),
                zwecke: vec![Zweck::Journal],
            }],
        },
    )
    .unwrap();
    let server = tiny_http::Server::http("127.0.0.1:0").unwrap();
    let port = server.server_addr().to_ip().unwrap().port();
    std::thread::spawn(move || dienst.laufen_mit(&server));
    let basis = format!("http://127.0.0.1:{port}");
    let netz = ppc_netz::Einstellung::default();

    let c = Entfernt::neu(
        &basis,
        "ppc-ledger-test",
        vec![0x5a; 32],
        vec![oeff.clone()],
        &netz,
    )
    .unwrap();
    assert_eq!(c.schluessel_abfragen().unwrap(), vec![oeff.clone()]);

    let k1 = koerper(1, 1, 5, "0".repeat(64));
    let s1 = c.signieren_lassen(&k1).unwrap();
    // Wiederholung derselben Anfrage: dasselbe Siegel.
    assert_eq!(c.signieren_lassen(&k1).unwrap(), s1);
    // Kein Anschluss: 409.
    let e = c
        .signieren_lassen(&koerper(3, 6, 9, "0".repeat(64)))
        .unwrap_err();
    assert!(e.contains("409"), "{e}");
    let k2 = koerper(2, 6, 9, hex::encode(s1.siegel.hash().unwrap()));
    c.signieren_lassen(&k2).unwrap();

    // Falsches Geheimnis: 401.
    let falsch = Entfernt::neu(
        &basis,
        "ppc-ledger-test",
        vec![0x5b; 32],
        vec![oeff.clone()],
        &netz,
    )
    .unwrap();
    assert!(falsch.schluessel_abfragen().unwrap_err().contains("401"));
    // Anderer konfigurierter Schlüssel: Antwort wird nicht angenommen.
    let anderer = Schluesselpaar::erzeugen("journal-netz", Zweck::Journal)
        .unwrap()
        .oeffentlich()
        .unwrap();
    let misstrauisch = Entfernt::neu(
        &basis,
        "ppc-ledger-test",
        vec![0x5a; 32],
        vec![anderer],
        &netz,
    )
    .unwrap();
    assert!(misstrauisch.signieren_lassen(&k2).is_err());
    let _ = std::fs::remove_dir_all(ordner);
}
