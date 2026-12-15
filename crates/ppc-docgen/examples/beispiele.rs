//! Erzeugt alle Beispielbelege in ein Verzeichnis (Vorschau und Prüfung in
//! `ci/belege-pruefen.sh`): je Beleg das PDF, bei Rechnung und Gutschrift die
//! eingebetteten XML-Dateien und die Peppol-Datei (UBL).
//!
//! `cargo run -p ppc-docgen --example beispiele -- <Verzeichnis>`

use std::path::PathBuf;

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let ziel = PathBuf::from(std::env::args().nth(1).ok_or("Verzeichnis fehlt")?);
    std::fs::create_dir_all(&ziel)?;
    for b in ppc_docgen::beispiel::alle() {
        let a = ppc_docgen::erzeugen(&b)?;
        std::fs::write(ziel.join(&a.pdf.name), &a.pdf.inhalt)?;
        for x in &a.xml {
            std::fs::write(ziel.join(format!("{}.{}", b.nummer, x.name)), &x.inhalt)?;
        }
        if b.art.ist_rechnung()
            && let Ok(u) = ppc_docgen::ubl::erzeugen(&b, &a.summen)
        {
            std::fs::write(ziel.join(format!("{}.peppol-ubl.xml", b.nummer)), u)?;
        }
        // Modell ohne Nummer für `ppc-core beleg-erzeugen` (Rauch- und Simulatortest).
        let mut ohne = b.clone();
        ohne.nummer.clear();
        std::fs::write(
            ziel.join(format!("{}.modell.json", b.nummer)),
            serde_json::to_vec_pretty(&ohne)?,
        )?;
        println!(
            "{} {} {}",
            b.nummer,
            a.pdf.inhalt.len(),
            hex::encode(a.pdf.sha256)
        );
    }
    Ok(())
}
