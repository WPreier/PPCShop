//! EPC-QR-Code („Zahlen mit Code“, EPC069-12 Version 002) für Überweisungen.
//!
//! Der Verwendungszweck ist die numerische Zahlungsreferenz (unstrukturiert),
//! das strukturierte Feld bleibt leer: es nimmt nur RF-Referenzen nach
//! ISO 11649 an (`docs/zahlungsreferenz.md`).

use qrcodegen::{QrCode, QrCodeEcc};

use crate::rechnen::dezimal;

/// Inhalt des Codes. `None`, wenn der Betrag außerhalb von 0,01 bis
/// 999.999.999,99 € liegt oder Pflichtfelder fehlen.
pub fn inhalt(name: &str, iban: &str, bic: &str, cent: i64, referenz: &str) -> Option<String> {
    if !(1..=99_999_999_999).contains(&cent) || name.is_empty() || iban.is_empty() {
        return None;
    }
    let name: String = name.chars().take(70).collect();
    let zweck: String = referenz.chars().take(140).collect();
    Some(format!(
        "BCD\n002\n1\nSCT\n{bic}\n{name}\n{}\nEUR{}\n\n\n{zweck}",
        iban.replace(' ', ""),
        dezimal(cent)
    ))
}

/// QR-Code als SVG (Fehlerkorrektur M, wie EPC069-12 verlangt), Ruhezone 4 Module.
pub fn svg(text: &str) -> Option<String> {
    let qr = QrCode::encode_text(text, QrCodeEcc::Medium).ok()?;
    let n = qr.size();
    let rand = 4;
    let mut pfad = String::new();
    for y in 0..n {
        for x in 0..n {
            if qr.get_module(x, y) {
                pfad.push_str(&format!("M{},{}h1v1h-1z", x + rand, y + rand));
            }
        }
    }
    let g = n + 2 * rand;
    Some(format!(
        "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n<svg xmlns=\"http://www.w3.org/2000/svg\" viewBox=\"0 0 {g} {g}\" shape-rendering=\"crispEdges\"><rect width=\"{g}\" height=\"{g}\" fill=\"#ffffff\"/><path d=\"{pfad}\" fill=\"#000000\"/></svg>\n"
    ))
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used)]
    use super::*;

    #[test]
    fn epc_inhalt() {
        let t = inhalt(
            "Ing. Wolfgang Preier",
            "AT61 1904 3002 3457 3201",
            "",
            12_345,
            "9382692027000001",
        )
        .unwrap();
        assert_eq!(
            t,
            "BCD\n002\n1\nSCT\n\nIng. Wolfgang Preier\nAT611904300234573201\nEUR123.45\n\n\n9382692027000001"
        );
        assert!(inhalt("X", "AT61", "", 0, "1").is_none());
        assert!(svg(&t).unwrap().starts_with("<?xml"));
    }
}
