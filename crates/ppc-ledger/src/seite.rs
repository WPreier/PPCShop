//! Öffentliche Seite `/siegel/` (ShopPlan Kap. 06 "Öffentliche Siegel").
//!
//! Eine statische HTML-Datei ohne Skripte und ohne fremde Quellen: Liste mit
//! Datum, Ereignisbereich, letztem Hash und Siegel-Hash; die Signaturen stehen
//! vollständig in der verlinkten Siegeldatei. Liegt im Repository
//! `ppcshop-siegel` neben den Dateien und wird von dort ausgeliefert.

use ppc_siegel::Siegel;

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

/// Erzeugt `index.html` für die Siegel, neuestes zuerst. `pfad` ist der
/// Ordner der Siegeldateien relativ zur Seite (z. B. `siegel/`).
pub fn seite(
    siegel: &[Siegel],
    pfad: &str,
    mit_zeitstempel: &dyn Fn(u64) -> bool,
) -> Result<String, String> {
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
    Ok(format!(
        r#"<!DOCTYPE html>
<html lang="de">
<head>
<meta charset="utf-8">
<meta name="viewport" content="width=device-width, initial-scale=1">
<title>Siegel des Journals – PPCShop</title>
<style>
body {{ font-family: system-ui, sans-serif; margin: 2rem auto; max-width: 75rem; padding: 0 1rem; line-height: 1.5; color: #1a1a1a; }}
table {{ border-collapse: collapse; width: 100%; font-size: .9rem; }}
th, td {{ border-bottom: 1px solid #ccc; padding: .4rem; text-align: left; vertical-align: top; }}
code {{ word-break: break-all; font-size: .8rem; }}
</style>
</head>
<body>
<h1>Siegel des Journals</h1>
<p>Jeden Tag wird das Journal des Shops versiegelt: Das Siegel enthält den Bereich der
Ereignisse, den Hash des letzten Ereignisses und eine Merkle-Wurzel über die Hashes aller Belege.
Es ist doppelt signiert, mit Ed25519 und mit ML-DSA-65 (FIPS 204); beide Signaturen müssen gültig sein.
Das Siegel enthält keine Geschäftsdaten. Zusätzlich bestätigt ein qualifizierter
Vertrauensdiensteanbieter nach eIDAS mit einem Zeitstempel (RFC 3161), wann das Siegel vorlag.</p>
<p>Wer eine Rechnung, ein Buchhaltungspaket oder eine Kopie des Journals hat, kann mit dem
quelloffenen Prüfprogramm <code>ppc-verify</code> und den öffentlichen Schlüsseln selbst nachweisen,
dass sie seit dem Siegel nicht verändert wurde:</p>
<pre><code>ppc-verify siegel {pfad} journal.jsonl schluessel/&lt;id&gt;.oeffentlich.json</code></pre>
<table>
<thead><tr><th>Nr.</th><th>Erstellt (UTC)</th><th>Ereignisse</th><th>Belege</th><th>Letzter Hash</th><th>Siegel-Hash</th><th>Schlüssel</th><th>Zeitstempel</th></tr></thead>
<tbody>
{zeilen}</tbody>
</table>
</body>
</html>
"#,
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
        let t = seite(&[s1, siegel(2, "j-1")], "siegel/", &|n| n == 2).unwrap();
        let p1 = t.find("siegel-000001.json").unwrap();
        let p2 = t.find("siegel-000002.json").unwrap();
        assert!(p2 < p1);
        assert!(t.contains("a&lt;b") && !t.contains("a<b"));
        assert!(t.contains("11&nbsp;–&nbsp;20"));
        assert!(!t.contains("<script"));
        assert!(t.contains("siegel-000002.tsr") && !t.contains("siegel-000001.tsr"));
    }
}
