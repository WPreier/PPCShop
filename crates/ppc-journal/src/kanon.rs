//! Kanonisches JSON nach RFC 8785 (JCS) für Journal-Inhalte.
//!
//! Zusätzlich zu RFC 8785 gelten die Regeln aus ShopPlan Kap. 40: Es gibt keine
//! Gleitkommazahlen. Beträge in Cent und Mengen stehen als Zeichenketten im
//! Inhalt (`"12990"`). Ganze Zahlen sind nur im sicheren Bereich von IEEE 754
//! (±(2^53 − 1)) erlaubt, damit jede Umsetzung (auch JavaScript im Prüfprogramm
//! für Kunden) dieselben Bytes erzeugt.

use serde_json::Value;

/// Größte ganze Zahl, die in JavaScript exakt darstellbar ist.
pub const MAX_SICHER: i64 = (1 << 53) - 1;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum KanonFehler {
    /// Gleitkommazahl an der angegebenen Stelle (JSON-Pointer).
    Gleitkomma(String),
    /// Ganze Zahl außerhalb von ±(2^53 − 1).
    ZahlZuGross(String),
    /// Oberste Ebene ist kein Objekt.
    KeinObjekt,
    /// Eingabe ist kein gültiges JSON.
    KeinJson(String),
}

impl std::fmt::Display for KanonFehler {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Gleitkomma(p) => write!(
                f,
                "Gleitkommazahl bei {p} (Beträge als Zeichenkette in Cent)"
            ),
            Self::ZahlZuGross(p) => write!(f, "Zahl bei {p} außerhalb ±(2^53-1)"),
            Self::KeinObjekt => write!(f, "Inhalt muss ein JSON-Objekt sein"),
            Self::KeinJson(e) => write!(f, "kein gültiges JSON: {e}"),
        }
    }
}

impl std::error::Error for KanonFehler {}

/// Kanonische Bytes eines Journal-Inhalts. Der Inhalt muss ein Objekt sein.
pub fn kanonisch(wert: &Value) -> Result<Vec<u8>, KanonFehler> {
    if !wert.is_object() {
        return Err(KanonFehler::KeinObjekt);
    }
    let mut aus = Vec::with_capacity(128);
    schreiben(wert, &mut aus, &mut String::new())?;
    Ok(aus)
}

/// Liest JSON-Text und gibt die kanonischen Bytes zurück.
pub fn kanonisch_aus_text(text: &str) -> Result<Vec<u8>, KanonFehler> {
    let wert: Value =
        serde_json::from_str(text).map_err(|e| KanonFehler::KeinJson(e.to_string()))?;
    kanonisch(&wert)
}

/// Prüft, ob `bytes` bereits genau die kanonische Form sind.
pub fn ist_kanonisch(bytes: &[u8]) -> bool {
    let Ok(text) = std::str::from_utf8(bytes) else {
        return false;
    };
    matches!(kanonisch_aus_text(text), Ok(k) if k == bytes)
}

fn schreiben(wert: &Value, aus: &mut Vec<u8>, pfad: &mut String) -> Result<(), KanonFehler> {
    match wert {
        Value::Null => aus.extend_from_slice(b"null"),
        Value::Bool(true) => aus.extend_from_slice(b"true"),
        Value::Bool(false) => aus.extend_from_slice(b"false"),
        Value::Number(n) => {
            if let Some(i) = n.as_i64() {
                if !(-MAX_SICHER..=MAX_SICHER).contains(&i) {
                    return Err(KanonFehler::ZahlZuGross(pfad_oder_wurzel(pfad)));
                }
                aus.extend_from_slice(i.to_string().as_bytes());
            } else if n.as_u64().is_some() {
                return Err(KanonFehler::ZahlZuGross(pfad_oder_wurzel(pfad)));
            } else {
                return Err(KanonFehler::Gleitkomma(pfad_oder_wurzel(pfad)));
            }
        }
        Value::String(s) => zeichenkette(s, aus),
        Value::Array(liste) => {
            aus.push(b'[');
            for (i, w) in liste.iter().enumerate() {
                if i > 0 {
                    aus.push(b',');
                }
                let laenge = pfad.len();
                pfad.push('/');
                pfad.push_str(&i.to_string());
                schreiben(w, aus, pfad)?;
                pfad.truncate(laenge);
            }
            aus.push(b']');
        }
        Value::Object(obj) => {
            // RFC 8785 3.2.3: Schlüssel nach UTF-16-Codeeinheiten sortiert.
            let mut schluessel: Vec<&String> = obj.keys().collect();
            schluessel.sort_by(|a, b| a.encode_utf16().cmp(b.encode_utf16()));
            aus.push(b'{');
            for (i, k) in schluessel.iter().enumerate() {
                if i > 0 {
                    aus.push(b',');
                }
                zeichenkette(k, aus);
                aus.push(b':');
                let laenge = pfad.len();
                pfad.push('/');
                pfad.push_str(&k.replace('~', "~0").replace('/', "~1"));
                schreiben(&obj[k.as_str()], aus, pfad)?;
                pfad.truncate(laenge);
            }
            aus.push(b'}');
        }
    }
    Ok(())
}

fn pfad_oder_wurzel(p: &str) -> String {
    if p.is_empty() { "/".into() } else { p.into() }
}

/// Zeichenkette wie ECMAScript `JSON.stringify` (RFC 8785 3.2.2.2).
fn zeichenkette(s: &str, aus: &mut Vec<u8>) {
    aus.push(b'"');
    for c in s.chars() {
        match c {
            '"' => aus.extend_from_slice(b"\\\""),
            '\\' => aus.extend_from_slice(b"\\\\"),
            '\u{08}' => aus.extend_from_slice(b"\\b"),
            '\u{0C}' => aus.extend_from_slice(b"\\f"),
            '\n' => aus.extend_from_slice(b"\\n"),
            '\r' => aus.extend_from_slice(b"\\r"),
            '\t' => aus.extend_from_slice(b"\\t"),
            c if (c as u32) < 0x20 => {
                aus.extend_from_slice(format!("\\u{:04x}", c as u32).as_bytes());
            }
            c => {
                let mut puffer = [0u8; 4];
                aus.extend_from_slice(c.encode_utf8(&mut puffer).as_bytes());
            }
        }
    }
    aus.push(b'"');
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn k(text: &str) -> String {
        String::from_utf8(kanonisch_aus_text(text).unwrap()).unwrap()
    }

    #[test]
    fn sortiert_schluessel_nach_utf16() {
        // Beispiel aus RFC 8785 3.2.3 (ohne Zahlen mit Nachkommastellen).
        let ein = r#"{"\u20ac":"Euro Sign","\r":"Carriage Return","\ufb33":"Hebrew Letter Dalet With Dagesh","1":"One","\ud83d\ude00":"Emoji: Grinning Face","\u0080":"Control","\u00f6":"Latin Small Letter O With Diaeresis"}"#;
        let erwartet = "{\"\\r\":\"Carriage Return\",\"1\":\"One\",\"\u{80}\":\"Control\",\"\u{f6}\":\"Latin Small Letter O With Diaeresis\",\"\u{20ac}\":\"Euro Sign\",\"\u{1f600}\":\"Emoji: Grinning Face\",\"\u{fb33}\":\"Hebrew Letter Dalet With Dagesh\"}";
        assert_eq!(k(ein), erwartet);
    }

    #[test]
    fn steuerzeichen_klein_hex() {
        assert_eq!(k(r#"{"a":"\u001f\u0007x\/"}"#), r#"{"a":"\u001f\u0007x/"}"#);
    }

    #[test]
    fn verschachtelt_ohne_leerraum() {
        assert_eq!(
            k(r#"{ "b" : [ 1 , { "d":true, "c":null } ], "a" : "x" }"#),
            r#"{"a":"x","b":[1,{"c":null,"d":true}]}"#
        );
    }

    #[test]
    fn gleitkomma_verboten() {
        assert_eq!(
            kanonisch(&json!({"betrag": {"netto": 12.5}})),
            Err(KanonFehler::Gleitkomma("/betrag/netto".into()))
        );
        assert!(matches!(
            kanonisch_aus_text(r#"{"a":1.0}"#),
            Err(KanonFehler::Gleitkomma(_))
        ));
        assert!(matches!(
            kanonisch_aus_text(r#"{"a":1e3}"#),
            Err(KanonFehler::Gleitkomma(_))
        ));
    }

    #[test]
    fn grosse_zahlen_verboten() {
        assert!(kanonisch(&json!({"n": MAX_SICHER})).is_ok());
        assert!(matches!(
            kanonisch(&json!({"n": MAX_SICHER + 1})),
            Err(KanonFehler::ZahlZuGross(_))
        ));
        assert!(matches!(
            kanonisch(&json!({"n": u64::MAX})),
            Err(KanonFehler::ZahlZuGross(_))
        ));
    }

    #[test]
    fn nur_objekte() {
        assert_eq!(kanonisch(&json!([1, 2])), Err(KanonFehler::KeinObjekt));
    }

    #[test]
    fn erkennt_kanonische_form() {
        assert!(ist_kanonisch(br#"{"a":"1","b":2}"#));
        assert!(!ist_kanonisch(br#"{"b":2,"a":"1"}"#));
        assert!(!ist_kanonisch(br#"{"a": "1"}"#));
    }
}
