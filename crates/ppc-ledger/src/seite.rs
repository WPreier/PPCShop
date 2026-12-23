// Co-author: OpenAI Codex
//! Public page `/siegel/` (ShopPlan, chap. 06 "Public Seals").
//!
//! A static HTML file without scripts and without foreign sources: list with date, event area, last
//! hash and seal hash; the signatures are completely in the linked seal file. Is in the repository
//! `ppcshop-siegel` next to the files and is delivered from there.
//!
//! One page per language. The texts are in `sprachen/siegel/*.json`; `node ci/sprachen.mjs --write`
//! collects them in `sprachen.json` next to this file. German is `index.html`.

use ppc_siegel::Siegel;
use std::collections::BTreeMap;

fn html(t: &str) -> String {
    let mut s = String::with_capacity(t.len());
    for c in t.chars() {
        match c {
            '&' => s.push_str("&amp;"),
            '<' => s.push_str("&lt;"),
            '>' => s.push_str("&gt;"),
            '"' => s.push_str("&quot;"),
            '\'' => s.push_str("&#39;"),
            _ => s.push(c),
        }
    }
    s
}

/// Texts per language code, each with the same keys (checked by `ci/sprachen.mjs`).
type Texte = BTreeMap<String, BTreeMap<String, String>>;

fn texte() -> Result<Texte, String> {
    serde_json::from_str(include_str!("sprachen.json")).map_err(|e| format!("sprachen.json: {e}"))
}

/// File name of the page in a language, next to `index.html`.
pub fn dateiname(sprache: &str) -> String {
    if sprache == "de" {
        "index.html".into()
    } else {
        format!("index.{sprache}.html")
    }
}

/// Produces the pages for the seals in all languages (language code, HTML), the latest seal first.
/// `pfad`: folder of the seal files relative to the page (e.g. `siegel/`).
pub fn seiten(
    siegel: &[Siegel],
    pfad: &str,
    mit_zeitstempel: &dyn Fn(u64) -> bool,
) -> Result<Vec<(String, String)>, String> {
    let mut zeilen = String::new();
    for s in siegel.iter().rev() {
        let k = &s.siegel;
        let h = hex::encode(k.hash().map_err(|e| e.to_string())?);
        let datei = format!("{}siegel-{:06}.json", html(pfad), k.nr);
        let tsr = if mit_zeitstempel(k.nr) {
            format!(
                "<a href=\"{}siegel-{:06}.tsr\">RFC&nbsp;3161</a>",
                html(pfad),
                k.nr
            )
        } else {
            "–".to_string()
        };
        zeilen.push_str(&format!(
            "<tr><td><a href=\"{datei}\">{}</a></td><td>{}</td><td>{}&nbsp;–&nbsp;{}</td>\
             <td>{}</td><td><code>{}</code></td><td><code>{}</code></td><td>{}</td><td>{tsr}</td></tr>\n",
            k.nr,
            html(&k.erstellt),
            k.von_seq,
            k.bis_seq,
            k.anzahl_belege,
            html(&k.letzter_hash),
            h,
            html(&k.schluessel),
        ));
    }
    let texte = texte()?;
    texte
        .iter()
        .map(|(sprache, t)| Ok((sprache.clone(), seite(&texte, sprache, t, pfad, &zeilen)?)))
        .collect()
}

fn seite(
    texte: &Texte,
    sprache: &str,
    t: &BTreeMap<String, String>,
    pfad: &str,
    zeilen: &str,
) -> Result<String, String> {
    let w = |k: &str| {
        t.get(k)
            .map(|w| html(w))
            .ok_or_else(|| format!("sprachen.json: {sprache}.{k} fehlt"))
    };
    let (mut verweise, mut auswahl) = (String::new(), String::new());
    for (code, t) in texte {
        let datei = dateiname(code);
        verweise.push_str(&format!(
            "<link rel=\"alternate\" hreflang=\"{code}\" href=\"{datei}\">\n"
        ));
        let aktuell = if code == sprache {
            " aria-current=\"page\""
        } else {
            ""
        };
        auswahl.push_str(&format!(
            "<a href=\"{datei}\" lang=\"{code}\" hreflang=\"{code}\"{aktuell}>{}</a>\n",
            html(t.get("name").map_or(code, |n| n))
        ));
    }
    let mut kopf = String::new();
    for k in [
        "number",
        "created",
        "events",
        "documents",
        "lastHash",
        "sealHash",
        "key",
        "timestamp",
    ] {
        kopf.push_str(&format!("<th>{}</th>", w(k)?));
    }
    Ok(format!(
        r#"<!DOCTYPE html>
<html lang="{sprache}">
<head>
<meta charset="utf-8">
<meta name="viewport" content="width=device-width, initial-scale=1">
<title>{titel} – PPCShop</title>
{verweise}<style>
body {{ font-family: system-ui, sans-serif; margin: 2rem auto; max-width: 75rem; padding: 0 1rem; line-height: 1.5; color: #1a1a1a; }}
table {{ border-collapse: collapse; width: 100%; font-size: .9rem; }}
th, td {{ border-bottom: 1px solid #ccc; padding: .4rem; text-align: left; vertical-align: top; }}
code {{ word-break: break-all; font-size: .8rem; }}
nav {{ display: flex; flex-wrap: wrap; gap: .3rem 1rem; font-size: .9rem; }}
nav a[aria-current] {{ font-weight: bold; }}
.liste {{ overflow-x: auto; }}
</style>
</head>
<body>
<nav>
{auswahl}</nav>
<h1>{titel}</h1>
<p>{einleitung}</p>
<p>{pruefen}</p>
<pre><code>ppc-verify siegel {pfad} journal.jsonl schluessel/&lt;id&gt;.oeffentlich.json</code></pre>
<div class="liste"><table>
<thead><tr>{kopf}</tr></thead>
<tbody>
{zeilen}</tbody>
</table></div>
</body>
</html>
"#,
        titel = w("title")?,
        einleitung = w("intro")?,
        pruefen = w("verify")?.replace("{programm}", "<code>ppc-verify</code>"),
        pfad = html(pfad),
    ))
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used)]
    use super::*;
    use ppc_siegel::{Schluesselpaar, Siegelkoerper, Zweck};

    fn siegel(nr: u64, schluessel: &str) -> Siegel {
        let paar = Schluesselpaar::erzeugen(schluessel, Zweck::Journal).unwrap();
        let k = Siegelkoerper {
            art: "PPC-SIEGEL".into(),
            version: 1,
            nr,
            von_seq: nr * 10 - 9,
            bis_seq: nr * 10,
            letzter_hash: "ab".repeat(32),
            merkle_wurzel: "cd".repeat(32),
            anzahl_belege: 3,
            erstellt: "2027-01-05T01:15:00.000000Z".into(),
            vorgaenger: "00".repeat(32),
            schluessel: schluessel.into(),
        };
        ppc_siegel::signieren(&k, &paar).unwrap()
    }

    #[test]
    fn neuestes_zuerst_und_maskiert() {
        let mut s1 = siegel(1, "j-1");
        s1.siegel.erstellt = "a<b".into(); // nur zum Prüfen der Maskierung
        let alle = seiten(&[s1, siegel(2, "j-1")], "siegel/", &|n| n == 2).unwrap();
        let t = &alle.iter().find(|(s, _)| s == "de").unwrap().1;
        let p1 = t.find("siegel-000001.json").unwrap();
        let p2 = t.find("siegel-000002.json").unwrap();
        assert!(p2 < p1);
        assert!(t.contains("a&lt;b") && !t.contains("a<b"));
        assert!(t.contains("11&nbsp;–&nbsp;20"));
        assert!(!t.contains("<script"));
        assert!(t.contains("siegel-000002.tsr") && !t.contains("siegel-000001.tsr"));
    }

    #[test]
    fn alle_sprachen_mit_verweisen() {
        let alle = seiten(&[siegel(1, "j-1")], "siegel/", &|_| false).unwrap();
        assert!(alle.len() >= 22);
        for (sprache, t) in &alle {
            assert!(t.contains(&format!("<html lang=\"{sprache}\">")));
            assert_eq!(t.matches("aria-current").count(), 2, "{sprache}"); // CSS and link
            assert!(t.contains("<code>ppc-verify</code>") && !t.contains("{programm}"));
            assert!(!t.contains("<script"));
            for (andere, _) in &alle {
                assert!(t.contains(&format!("href=\"{}\"", dateiname(andere))));
            }
        }
        let en = &alle.iter().find(|(s, _)| s == "en").unwrap().1;
        assert!(en.contains("<h1>Journal seals</h1>") && !en.contains("Ereignisse"));
    }
}
