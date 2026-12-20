// Co-author: OpenAI Codex
//! The fixed test vectors must exist (decrease level 0: "hash vectors passed").

#![allow(clippy::unwrap_used)]

use ppc_journal::kette::{self, BruchArt, Gespeichert};
use ppc_journal::vektoren::{self, Vektordatei, hex32};

fn laden() -> Vektordatei {
    let text = include_str!("../../../journal/vektoren-v1.json");
    serde_json::from_str(text).expect("Vektordatei lesbar")
}

#[test]
fn zwanzig_vektoren_bestehen() {
    let d = laden();
    assert_eq!(d.ereignisse.len(), 20);
    vektoren::pruefen(&d).unwrap();
}

#[test]
fn veraenderung_wird_an_der_richtigen_stelle_erkannt() {
    let d = laden();
    let mut kette_daten: Vec<Gespeichert> = d
        .ereignisse
        .iter()
        .map(|v| Gespeichert {
            ereignis: v.ereignis().unwrap(),
            hash: hex32(&v.hash).unwrap(),
        })
        .collect();
    // JOU-02: An amount will be changed later.
    let alt = String::from_utf8(kette_daten[9].ereignis.payload_kanon.clone()).unwrap();
    kette_daten[9].ereignis.payload_kanon = alt.replace("137976", "137975").into_bytes();
    let bruch = kette::pruefen_ganz(&kette_daten).unwrap_err();
    assert_eq!(bruch.seq, 10);
    assert!(matches!(bruch.art, BruchArt::Hash { .. }));

    // An event is missing.
    let mut luecke = laden_kette();
    luecke.remove(4);
    let bruch = kette::pruefen_ganz(&luecke).unwrap_err();
    assert_eq!(bruch.seq, 6);
    assert_eq!(bruch.art, BruchArt::SeqLuecke { erwartet: 5 });
}

fn laden_kette() -> Vec<Gespeichert> {
    laden()
        .ereignisse
        .iter()
        .map(|v| Gespeichert {
            ereignis: v.ereignis().unwrap(),
            hash: hex32(&v.hash).unwrap(),
        })
        .collect()
}
