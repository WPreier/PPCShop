//! Display texts for operators and API clients.
//!
//! The program works with German messages internally. This crate translates them at the outermost
//! edge, just before printing or answering. Journal, database, hashes and signed contents always
//! keep the original text; nothing in here may be called on the way into them.
//!
//! The table is `sprachen/meldungen/en.tsv`. `node ci/sprachen.mjs` checks that every German
//! message in the source code has an entry.

use std::sync::LazyLock;

const TABELLE: &str = include_str!("../../../sprachen/meldungen/en.tsv");
/// Nested messages ("Vorlage: ungültiger Pfad x") are translated up to this depth.
const TIEFE: u8 = 4;

struct Muster {
    /// Fixed parts of the German text around the placeholders.
    teile: Vec<&'static str>,
    englisch: &'static str,
}

/// Longest fixed text first, so that a specific message wins over a general one.
static MUSTER: LazyLock<Vec<Muster>> = LazyLock::new(|| {
    let mut m: Vec<Muster> = TABELLE
        .lines()
        .filter(|z| !z.starts_with('#'))
        .filter_map(|z| z.split_once('\t'))
        .map(|(de, englisch)| Muster {
            teile: de.split("{}").collect(),
            englisch,
        })
        .collect();
    m.sort_by_key(|m| std::cmp::Reverse(m.teile.iter().map(|t| t.len()).sum::<usize>()));
    m
});

/// Values at the placeholders, if the whole text has the form of the pattern.
fn werte<'t>(teile: &[&str], text: &'t str) -> Option<Vec<&'t str>> {
    let (erstes, rest) = teile.split_first()?;
    let Some((letztes, mitte)) = rest.split_last() else {
        return (text == *erstes).then(Vec::new);
    };
    let mut t = text.strip_prefix(erstes)?.strip_suffix(letztes)?;
    let mut v = Vec::with_capacity(rest.len());
    for teil in mitte {
        let (wert, danach) = t.split_once(teil)?;
        v.push(wert);
        t = danach;
    }
    v.push(t);
    v.iter().all(|w| !w.is_empty()).then_some(v)
}

fn einsetzen(vorlage: &str, werte: &[String]) -> String {
    let mut aus = String::with_capacity(vorlage.len());
    let mut naechster = 0;
    let mut rest = vorlage;
    while let Some((vor, nach)) = rest.split_once('{') {
        let Some((nummer, danach)) = nach.split_once('}') else {
            break;
        };
        aus.push_str(vor);
        let i = nummer.parse().unwrap_or(naechster);
        naechster += 1;
        if let Some(w) = werte.get(i) {
            aus.push_str(w);
        }
        rest = danach;
    }
    aus.push_str(rest);
    aus
}

fn uebersetzen(text: &str, tiefe: u8) -> String {
    if tiefe == 0 {
        return text.to_string();
    }
    for m in MUSTER.iter() {
        if let Some(w) = werte(&m.teile, text) {
            let w: Vec<String> = w.iter().map(|w| uebersetzen(w, tiefe - 1)).collect();
            return einsetzen(m.englisch, &w);
        }
    }
    // Lists of messages and "file: message".
    for trenner in ["; ", ": "] {
        if let Some((a, b)) = text.split_once(trenner) {
            return format!(
                "{}{trenner}{}",
                uebersetzen(a, tiefe - 1),
                uebersetzen(b, tiefe - 1)
            );
        }
    }
    text.to_string()
}

/// English version of a message; unknown text comes back unchanged.
pub fn englisch(text: &str) -> String {
    text.split('\n')
        .map(|zeile| uebersetzen(zeile, TIEFE))
        .collect::<Vec<_>>()
        .join("\n")
}

/// English version of a Markdown table, cell by cell.
pub fn tabelle_englisch(text: &str) -> String {
    text.split('\n')
        .map(|zeile| {
            zeile
                .split(" | ")
                .map(|zelle| {
                    let kern = zelle.trim_matches(|c| c == '|' || c == ' ');
                    zelle.replacen(
                        kern,
                        &uebersetzen(kern, TIEFE),
                        usize::from(!kern.is_empty()),
                    )
                })
                .collect::<Vec<_>>()
                .join(" | ")
        })
        .collect::<Vec<_>>()
        .join("\n")
}

/// `PPC_LANG=en` selects English output. German stays the default because existing jobs read it.
pub fn ist_englisch() -> bool {
    std::env::var("PPC_LANG").is_ok_and(|v| v.to_ascii_lowercase().starts_with("en"))
}

/// Message in the language of the operator.
pub fn text(meldung: impl std::fmt::Display) -> String {
    let t = meldung.to_string();
    if ist_englisch() { englisch(&t) } else { t }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn feste_texte_und_werte() {
        assert_eq!(englisch("Sitzung unbekannt"), "Unknown session");
        assert_eq!(
            englisch("Konto darf höchstens Stufe 2"),
            "Account is limited to level 2"
        );
        assert_eq!(
            englisch("Bruch bei seq 7: prev_hash passt nicht"),
            "Break at seq 7: prev_hash does not match"
        );
    }

    #[test]
    fn reihenfolge_der_werte() {
        assert_eq!(
            englisch("A-000001: im Lager wien sind nur 3 Stück frei (Rest reserviert)"),
            "A-000001: only 3 pieces are free in warehouse wien (the rest is reserved)"
        );
    }

    #[test]
    fn verschachtelt_und_listen() {
        assert_eq!(
            englisch(
                "Pflichtangaben fehlen: positionen: mindestens eine Position; waehrung: derzeit nur EUR"
            ),
            "Mandatory details missing: positionen: at least one line item; waehrung: currently EUR only"
        );
        assert_eq!(englisch("a.json: ungültiges Datum"), "a.json: invalid date");
    }

    #[test]
    fn unbekanntes_bleibt() {
        for t in [
            "",
            "No such file (os error 2)",
            "Usage: ppc-core migrate",
            "a {b} c",
        ] {
            assert_eq!(englisch(t), t);
        }
    }

    #[test]
    fn tabelle() {
        assert_eq!(
            tabelle_englisch("| Zahlungen | `zahlung` | täglich | 2 |\n"),
            "| Payments | `zahlung` | daily | 2 |\n"
        );
    }

    #[test]
    fn platzhalter_stimmen() {
        for m in MUSTER.iter() {
            let werte: Vec<String> = (1..m.teile.len()).map(|i| format!("<{i}>")).collect();
            let e = einsetzen(m.englisch, &werte);
            for w in &werte {
                assert!(e.contains(w.as_str()), "{}", m.englisch);
            }
            assert!(!e.contains('{'), "{}", m.englisch);
        }
    }
}
