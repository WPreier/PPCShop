//! `ppc-verify`: prüft Kette, `seq` und Kanonisierung des Journals.
//!
//! Getrennt von `ppc-journal` geschrieben, damit ein Fehler im Schreibweg nicht
//! durch denselben Fehler im Prüfweg verdeckt wird. Jeder (Steuerberatung,
//! Betriebsprüfung, Kunde) kann das Programm mit einer Journal-Kopie ausführen.
//!
//! Eingabe ist eine Liste von Ereignissen mit den Feldern des Hash-Vertrags v1.
//! Weitere Felder werden ignoriert, damit neuere Exporte lesbar bleiben.

use serde::Deserialize;
use serde_json::Value;
use sha2::{Digest, Sha256};

pub mod siegel;

/// Ein Ereignis, wie es ein Export oder die Vektordatei liefert.
#[derive(Debug, Clone, Deserialize)]
pub struct Zeile {
    pub seq: u64,
    pub event_id: String,
    pub prev_hash: String,
    pub typ: String,
    pub schema_version: u16,
    pub zeitpunkt_us: i64,
    #[serde(default)]
    pub geschaefts_ref: String,
    /// Kanonischer Inhalt als Text.
    pub payload_kanon: String,
    pub hash: String,
    /// Beleg-Hashes (Hex) für den Merkle-Baum der Siegel; fehlt in der Vektordatei.
    #[serde(default)]
    pub doc_sha256: Vec<String>,
}

/// Ergebnis einer erfolgreichen Prüfung.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Bericht {
    pub anzahl: u64,
    pub letzte_seq: u64,
    pub letzter_hash: String,
}

/// Erste gefundene Abweichung.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Befund {
    pub seq: u64,
    pub text: String,
}

impl std::fmt::Display for Befund {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "BRUCH ab seq {}: {}", self.seq, self.text)
    }
}

impl std::error::Error for Befund {}

/// SHA-256 nach Hash-Vertrag v1, eigene Umsetzung.
pub fn ereignis_hash(z: &Zeile) -> Result<[u8; 32], String> {
    let uuid = uuid_bytes(&z.event_id)?;
    let prev = hex::decode(&z.prev_hash).map_err(|e| format!("prev_hash: {e}"))?;
    if prev.len() != 32 {
        return Err("prev_hash ist nicht 32 Bytes lang".into());
    }
    let mut h = Sha256::new();
    h.update(b"PPC-JOURNAL\x00\x01");
    h.update(z.seq.to_be_bytes());
    h.update(uuid);
    h.update(&prev);
    feld16(&mut h, z.typ.as_bytes())?;
    h.update(z.schema_version.to_be_bytes());
    h.update(z.zeitpunkt_us.to_be_bytes());
    feld16(&mut h, z.geschaefts_ref.as_bytes())?;
    let p = z.payload_kanon.as_bytes();
    let n = u32::try_from(p.len()).map_err(|_| "payload_kanon zu lang".to_string())?;
    h.update(n.to_be_bytes());
    h.update(p);
    Ok(h.finalize().into())
}

fn feld16(h: &mut Sha256, b: &[u8]) -> Result<(), String> {
    let n = u16::try_from(b.len()).map_err(|_| "Feld länger als 65535 Bytes".to_string())?;
    h.update(n.to_be_bytes());
    h.update(b);
    Ok(())
}

fn uuid_bytes(s: &str) -> Result<[u8; 16], String> {
    let rein: String = s.chars().filter(|c| *c != '-').collect();
    if rein.len() != 32 || s.len() != 36 {
        return Err(format!("event_id ist keine UUID: {s}"));
    }
    let v = hex::decode(&rein).map_err(|e| format!("event_id: {e}"))?;
    let mut a = [0u8; 16];
    a.copy_from_slice(&v);
    Ok(a)
}

/// Prüft eine Kette ab seq 1.
pub fn kette_pruefen(zeilen: &[Zeile]) -> Result<Bericht, Befund> {
    let mut vorher_seq = 0u64;
    let mut vorher_hash = "0".repeat(64);
    for z in zeilen {
        let fehler = |text: String| Befund { seq: z.seq, text };
        if z.seq != vorher_seq + 1 {
            return Err(fehler(format!("seq {} folgt auf {vorher_seq}", z.seq)));
        }
        if !z.prev_hash.eq_ignore_ascii_case(&vorher_hash) {
            return Err(fehler("prev_hash ist nicht der Hash des Vorgängers".into()));
        }
        if !kanonisch_pruefen(&z.payload_kanon) {
            return Err(fehler(
                "payload_kanon ist nicht kanonisch (RFC 8785, Kap. 40)".into(),
            ));
        }
        let h = ereignis_hash(z).map_err(fehler)?;
        if !hex::encode(h).eq_ignore_ascii_case(&z.hash) {
            return Err(fehler(format!(
                "gespeicherter Hash {} passt nicht, berechnet {}",
                z.hash,
                hex::encode(h)
            )));
        }
        vorher_seq = z.seq;
        vorher_hash = hex::encode(h);
    }
    Ok(Bericht {
        anzahl: zeilen.len() as u64,
        letzte_seq: vorher_seq,
        letzter_hash: vorher_hash,
    })
}

/// Liest JSON Lines (ein Ereignis je Zeile).
pub fn jsonl_lesen(text: &str) -> Result<Vec<Zeile>, String> {
    text.lines()
        .enumerate()
        .filter(|(_, l)| !l.trim().is_empty())
        .map(|(i, l)| serde_json::from_str(l).map_err(|e| format!("Zeile {}: {e}", i + 1)))
        .collect()
}

/// Liest die Vektordatei (`{"vertrag":1,"ereignisse":[…]}`).
pub fn vektoren_lesen(text: &str) -> Result<Vec<Zeile>, String> {
    #[derive(Deserialize)]
    struct Datei {
        vertrag: u8,
        ereignisse: Vec<Zeile>,
    }
    let d: Datei = serde_json::from_str(text).map_err(|e| e.to_string())?;
    if d.vertrag != 1 {
        return Err(format!("Vertrag {} wird nicht unterstützt", d.vertrag));
    }
    Ok(d.ereignisse)
}

/// Ist der Text genau die kanonische Form nach RFC 8785 und Kap. 40?
pub fn kanonisch_pruefen(text: &str) -> bool {
    let Ok(wert) = serde_json::from_str::<Value>(text) else {
        return false;
    };
    if !wert.is_object() {
        return false;
    }
    let mut neu = String::with_capacity(text.len());
    if !ausgeben(&wert, &mut neu) {
        return false;
    }
    neu == text
}

pub(crate) fn ausgeben(w: &Value, s: &mut String) -> bool {
    match w {
        Value::Null => s.push_str("null"),
        Value::Bool(b) => s.push_str(if *b { "true" } else { "false" }),
        Value::Number(n) => match n.as_i64() {
            Some(i) if i.unsigned_abs() < (1u64 << 53) => s.push_str(&i.to_string()),
            _ => return false,
        },
        Value::String(t) => text_ausgeben(t, s),
        Value::Array(a) => {
            s.push('[');
            for (i, x) in a.iter().enumerate() {
                if i > 0 {
                    s.push(',');
                }
                if !ausgeben(x, s) {
                    return false;
                }
            }
            s.push(']');
        }
        Value::Object(o) => {
            let mut paare: Vec<(Vec<u16>, &String, &Value)> = o
                .iter()
                .map(|(k, v)| (k.encode_utf16().collect(), k, v))
                .collect();
            paare.sort_by(|a, b| a.0.cmp(&b.0));
            s.push('{');
            for (i, (_, k, v)) in paare.into_iter().enumerate() {
                if i > 0 {
                    s.push(',');
                }
                text_ausgeben(k, s);
                s.push(':');
                if !ausgeben(v, s) {
                    return false;
                }
            }
            s.push('}');
        }
    }
    true
}

fn text_ausgeben(t: &str, s: &mut String) {
    s.push('"');
    for c in t.chars() {
        match c {
            '"' => s.push_str("\\\""),
            '\\' => s.push_str("\\\\"),
            '\n' => s.push_str("\\n"),
            '\r' => s.push_str("\\r"),
            '\t' => s.push_str("\\t"),
            '\u{8}' => s.push_str("\\b"),
            '\u{c}' => s.push_str("\\f"),
            c if c < ' ' => s.push_str(&format!("\\u{:04x}", c as u32)),
            c => s.push(c),
        }
    }
    s.push('"');
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn vektoren_mit_eigenem_code() {
        let z = vektoren_lesen(include_str!("../../../journal/vektoren-v1.json")).unwrap();
        let b = kette_pruefen(&z).unwrap();
        assert_eq!(b.anzahl, 20);
        assert_eq!(b.letzte_seq, 20);
    }

    #[test]
    fn meldet_bruch_ab_veraenderter_stelle() {
        let mut z = vektoren_lesen(include_str!("../../../journal/vektoren-v1.json")).unwrap();
        z[6].geschaefts_ref = "AN-2027-0002".into();
        let f = kette_pruefen(&z).unwrap_err();
        assert_eq!(f.seq, 7);
    }

    #[test]
    fn nicht_kanonisch_wird_erkannt() {
        assert!(kanonisch_pruefen(r#"{"a":"1","b":[true,null]}"#));
        assert!(!kanonisch_pruefen(r#"{"b":"1","a":"2"}"#));
        assert!(!kanonisch_pruefen(r#"{"a":1.5}"#));
        assert!(!kanonisch_pruefen(r#"{"a":"\u00e4"}"#));
        assert!(kanonisch_pruefen(r#"{"a":"ä"}"#));
    }
}
