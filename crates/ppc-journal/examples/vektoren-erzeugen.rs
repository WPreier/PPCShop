//! Erzeugt `journal/vektoren-v1.json`.
//!
//! Nur einmal zum Anlegen gedacht: Die Datei ist danach fest und darf sich nicht
//! mehr ändern (Vertragsversion 1). Neue Fälle bekommen eine neue Datei.
//!
//! cargo run -p ppc-journal --example vektoren-erzeugen > journal/vektoren-v1.json

use ppc_journal::vektoren::{Vektor, Vektordatei, zeit_text};
use ppc_journal::{Ereignis, NULL_HASH, kanon};
use serde_json::{Value, json};
use uuid::Uuid;

fn main() {
    // 2027-01-01T07:30:00Z, danach unregelmäßige Abstände.
    let start_us: i64 = 1_798_788_600_000_000;
    let faelle: Vec<(&str, u16, &str, Value)> = vec![
        (
            "KUNDE_ANGELEGT",
            1,
            "",
            json!({"kunde": "K-000001", "art": "FIRMA", "land": "AT"}),
        ),
        (
            "KONTO_BESTAETIGT",
            1,
            "",
            json!({"weg": "ADMIN", "kunde": "K-000001"}),
        ),
        (
            "WARENEINGANG",
            1,
            "LS-2027-0001",
            json!({
                "unit_id": "SN-AB12345", "lieferant": "L-0003", "menge": "1",
                "lot_id": "L-0003/2027-01-04T07:31:12Z/LS-2027-0001",
                "kosten": {"einkauf_cent": "41990", "fracht_cent": "690"}
            }),
        ),
        (
            "EINGANGSKONTROLLE",
            1,
            "LS-2027-0001",
            json!({
                "ergebnis": "OK", "kontrolleur": "P-01", "anmerkung": "Karton leicht eingedrückt, Ware unbeschädigt"
            }),
        ),
        (
            "PREIS_VEROEFFENTLICHT",
            1,
            "",
            json!({
                "artikel": "A-100200", "netto_cent": "54990", "ust_satz": "20", "gueltig_ab": "2027-01-04T08:00:00Z"
            }),
        ),
        (
            "ANGEBOT_ERSTELLT",
            1,
            "AN-2027-0001",
            json!({
                "kunde": "K-000001", "positionen": [
                    {"artikel": "A-100200", "menge": "2", "netto_cent": "54990"},
                    {"artikel": "D-EINRICHTUNG", "menge": "1", "netto_cent": "9000"}
                ]
            }),
        ),
        (
            "ANGEBOT_ANGENOMMEN",
            1,
            "AN-2027-0001",
            json!({"kunde": "K-000001"}),
        ),
        (
            "AUFTRAG_ANGENOMMEN",
            1,
            "AU-2027-0001",
            json!({"angebot": "AN-2027-0001", "zahlart": "RECHNUNG"}),
        ),
        (
            "VERKAUF",
            1,
            "RE-2027-0001",
            json!({
                "unit_id": "SN-AB12345", "erloes_cent": "54990",
                "rabatte": [{"art": "ZAHLART_UEBERWEISUNG", "cent": "-1100"}], "spesen_cent": "0"
            }),
        ),
        (
            "RECHNUNG_ERSTELLT",
            1,
            "RE-2027-0001",
            json!({
                "brutto_cent": "137976", "netto_cent": "114980", "ust": [{"satz": "20", "cent": "22996"}],
                "faellig": "2027-01-18"
            }),
        ),
        (
            "ERECHNUNG_UEBERMITTELT",
            1,
            "RE-2027-0001",
            json!({"format": "ebInterface 6.1", "weg": "MAIL"}),
        ),
        (
            "UEBERGABE",
            1,
            "LI-2027-0001",
            json!({"unit_id": "SN-AB12345", "art": "PERSOENLICH", "geraet": "Z-02"}),
        ),
        (
            "ZAHLUNG_EINGEGANGEN",
            1,
            "RE-2027-0001",
            json!({"cent": "137976", "weg": "UEBERWEISUNG", "camt_ref": "SPK-20270111-0007"}),
        ),
        (
            "STORNO",
            1,
            "RE-2027-0001",
            json!({"grund": "Testfall Storno (JOU-04)", "storno_von_seq": 10}),
        ),
        // Sonderfälle der Kanonisierung (RFC 8785):
        (
            "BELEG_ERFASST",
            1,
            "ER-2027-0001",
            json!({
                "\u{20ac}": "Euro", "\r": "CR", "1": "eins", "\u{80}": "Steuerzeichen", "\u{f6}": "ö",
                "\u{1f600}": "Emoji", "\u{fb33}": "Hebräisch"
            }),
        ),
        (
            "BELEG_ERFASST",
            1,
            "ER-2027-0002",
            json!({
                "text": "Zeile 1\nZeile 2\t\"Zitat\" \\ Rückstrich / Schrägstrich \u{0007}\u{001f}",
                "leer": "", "nichts": null, "ja": true, "nein": false, "liste": []
            }),
        ),
        (
            "INVENTUR",
            2,
            "",
            json!({"zaehlung": "2027-Q1", "anzahl_positionen": 1234, "grenze": 9007199254740991_i64}),
        ),
        (
            "ADMIN_AKTION",
            1,
            "",
            json!({
                "aktion": "KUNDENREGEL_GEAENDERT", "stufe": 3, "it_ticket": "T-2027-00042", "passkey": "bestaetigt"
            }),
        ),
        (
            "SIEGEL",
            1,
            "SIEGEL-2027-01-04",
            json!({
                "von_seq": 1, "bis_seq": 18, "merkle_wurzel": "e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855"
            }),
        ),
        (
            "ZUKUNFT_NUR_INFORMATION",
            7,
            "äöü",
            json!({"neu": {"tief": {"verschachtelt": ["a", 1, {"z": "", "a": "x"}]}}}),
        ),
    ];

    let abstaende_s: [i64; 20] = [
        0, 95, 1_801, 2_402, 3_000, 3_600, 7_201, 7_299, 86_400, 86_401, 86_460, 90_000, 604_800,
        604_861, 700_000, 700_001, 777_777, 800_000, 863_999, 864_000,
    ];
    let bruchteile_us: [i64; 20] = [
        0, 1, 999_999, 120_000, 500_000, 7, 0, 654_321, 1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 123_456,
    ];

    let mut prev = NULL_HASH;
    let mut ereignisse = Vec::new();
    for (i, (typ, schema, referenz, payload)) in faelle.into_iter().enumerate() {
        let seq = i as u64 + 1;
        let event_id = Uuid::from_u128(0x0194_3b2a_0000_7000_8000_0000_0000_0000 | seq as u128);
        let us = start_us + abstaende_s[i] * 1_000_000 + bruchteile_us[i];
        let k = kanon::kanonisch(&payload).expect("Inhalt ist kanonisierbar");
        let e = Ereignis {
            seq,
            event_id,
            prev_hash: prev,
            typ: typ.to_string(),
            schema_version: schema,
            zeitpunkt_us: us,
            geschaefts_ref: referenz.to_string(),
            payload_kanon: k.clone(),
        };
        let eingabe = e.hash_eingabe().expect("gültig");
        let h = e.hash().expect("gültig");
        ereignisse.push(Vektor {
            seq,
            event_id,
            prev_hash: hex::encode(prev),
            typ: typ.to_string(),
            schema_version: schema,
            zeitpunkt: zeit_text(us).expect("Zeit"),
            zeitpunkt_us: us,
            geschaefts_ref: referenz.to_string(),
            payload,
            payload_kanon: String::from_utf8(k).expect("UTF-8"),
            hash_eingabe_hex: hex::encode(eingabe),
            hash: hex::encode(h),
        });
        prev = h;
    }
    let datei = Vektordatei {
        beschreibung: "Testvektoren Hash-Vertrag Ereignis-Version 1 (ShopPlan Kap. 40). 20 Ereignisse als Kette ab seq 1. Jede Umsetzung muss payload zu payload_kanon kanonisieren (RFC 8785), daraus hash_eingabe_hex bilden und hash erhalten. Datei ist fest; Änderungen nur als neue Vertragsversion.".into(),
        vertrag: 1,
        ereignisse,
    };
    println!("{}", serde_json::to_string_pretty(&datei).expect("JSON"));
}
