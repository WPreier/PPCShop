//! PDF/A-3b mit Typst als Bibliothek (ADR-18).
//!
//! Die Vorlage `vorlagen/belege/beleg.typ` liest die aufbereiteten Daten aus
//! `/daten.json`, den Zahlcode aus `/zahlcode.svg` und hängt die E-Rechnungen
//! als zugeordnete Dateien an (`AFRelationship /Alternative`). Es gibt kein
//! Dateisystem und kein Netz: Typst sieht nur diese Dateien und die
//! mitgelieferten Schriften (Source Sans 3, SIL OFL 1.1). Gleiche Daten
//! ergeben byte-gleiche PDFs (feste Dokumentkennung, Datum aus dem Beleg).
//!
//! Für Factur-X ergänzt [`facturx_xmp`] die XMP-Metadaten um das
//! `fx`-Schema (Factur-X 1.0 Kap. 6.2) als inkrementelle Aktualisierung; das
//! von Typst erzeugte PDF bleibt dabei Byte für Byte unverändert davor.

use std::collections::HashMap;

use typst::diag::{FileError, FileResult};
use typst::foundations::{Bytes, Datetime, Smart};
use typst::syntax::{FileId, RootedPath, Source, VirtualPath, VirtualRoot};
use typst::text::{Font, FontBook};
use typst::utils::LazyHash;
use typst::{Library, LibraryExt, World};
use typst_layout::PagedDocument;
use typst_pdf::{PdfOptions, PdfStandard, PdfStandards};

/// Die Vorlage für alle sechs Belegarten.
pub const VORLAGE: &str = include_str!("../../../vorlagen/belege/beleg.typ");
/// Fassung der Vorlage; wird bei jeder sichtbaren Änderung erhöht
/// (Freigabe einer neuen Fassung mit Passkey, Kap. 12, kommt mit der Admin-API).
pub const VORLAGE_FASSUNG: u32 = 1;

static SCHRIFTEN: [&[u8]; 3] = [
    include_bytes!("../../../vorlagen/schriften/SourceSans3-Regular.otf"),
    include_bytes!("../../../vorlagen/schriften/SourceSans3-Bold.otf"),
    include_bytes!("../../../vorlagen/schriften/SourceSans3-It.otf"),
];

/// Kennung der Vorlage im Beleg: `beleg-1@<12 Hex-Zeichen SHA-256>`.
pub fn vorlage_kennung() -> String {
    use sha2::{Digest, Sha256};
    let h = Sha256::digest(VORLAGE.as_bytes());
    format!("beleg-{VORLAGE_FASSUNG}@{}", &hex::encode(h)[..12])
}

fn datei_id(pfad: &str) -> Result<FileId, String> {
    let vp = VirtualPath::new(pfad).map_err(|_| format!("ungültiger Pfad {pfad}"))?;
    Ok(RootedPath::new(VirtualRoot::Project, vp).intern())
}

struct Welt {
    bibliothek: LazyHash<Library>,
    buch: LazyHash<FontBook>,
    schriften: Vec<Font>,
    haupt: Source,
    dateien: HashMap<FileId, Bytes>,
    heute: Datetime,
}

impl World for Welt {
    fn library(&self) -> &LazyHash<Library> {
        &self.bibliothek
    }
    fn book(&self) -> &LazyHash<FontBook> {
        &self.buch
    }
    fn main(&self) -> FileId {
        self.haupt.id()
    }
    fn source(&self, id: FileId) -> FileResult<Source> {
        if id == self.haupt.id() {
            Ok(self.haupt.clone())
        } else {
            Err(FileError::NotSource)
        }
    }
    fn file(&self, id: FileId) -> FileResult<Bytes> {
        self.dateien
            .get(&id)
            .cloned()
            .ok_or_else(|| FileError::NotFound(id.get().vpath().get_without_slash().into()))
    }
    fn font(&self, index: usize) -> Option<Font> {
        self.schriften.get(index).cloned()
    }
    fn today(&self, _offset: Option<typst::foundations::Duration>) -> Option<Datetime> {
        Some(self.heute)
    }
}

/// Sammelt den sichtbaren Text aller Seiten (für den Vergleich PDF ↔ XML).
fn text_sammeln(rahmen: &typst::layout::Frame, aus: &mut String) {
    for (_, eintrag) in rahmen.items() {
        match eintrag {
            typst::layout::FrameItem::Group(g) => text_sammeln(&g.frame, aus),
            typst::layout::FrameItem::Text(t) => {
                aus.push_str(&t.text);
                aus.push(' ');
            }
            _ => {}
        }
    }
}

/// Setzt die Vorlage mit den Dateien (Pfad → Inhalt) zu einem PDF/A-3b.
/// Liefert das PDF und den sichtbaren Text.
pub fn setzen(
    dateien: &[(&str, Vec<u8>)],
    ident: &str,
    datum: jiff::civil::Date,
) -> Result<(Vec<u8>, String), String> {
    let schriften: Vec<Font> = SCHRIFTEN
        .iter()
        .flat_map(|d| Font::iter(Bytes::new(*d)))
        .collect();
    let heute = Datetime::from_ymd(
        i32::from(datum.year()),
        u8::try_from(datum.month()).map_err(|e| e.to_string())?,
        u8::try_from(datum.day()).map_err(|e| e.to_string())?,
    )
    .ok_or("ungültiges Datum")?;
    let welt = Welt {
        bibliothek: LazyHash::new(Library::default()),
        buch: LazyHash::new(FontBook::from_fonts(&schriften)),
        schriften,
        haupt: Source::new(datei_id("/beleg.typ")?, VORLAGE.to_string()),
        dateien: dateien
            .iter()
            .map(|(p, d)| Ok((datei_id(p)?, Bytes::new(d.clone()))))
            .collect::<Result<_, String>>()?,
        heute,
    };
    let ergebnis = typst::compile::<PagedDocument>(&welt);
    let dokument = ergebnis.output.map_err(|fehler| {
        fehler
            .iter()
            .map(|f| f.message.to_string())
            .collect::<Vec<_>>()
            .join("; ")
    })?;
    let standards = PdfStandards::new(&[PdfStandard::A_3b]).map_err(|e| e.message().to_string())?;
    let optionen = PdfOptions {
        ident: Smart::Custom(ident.to_string()),
        creator: Smart::Custom(Some(format!(
            "PPCShop ppc-docgen {} (Typst)",
            env!("CARGO_PKG_VERSION")
        ))),
        timestamp: Some(typst_pdf::Timestamp::new_utc(heute)),
        standards,
        ..PdfOptions::default()
    };
    let mut text = String::new();
    for seite in dokument.pages() {
        text_sammeln(&seite.frame, &mut text);
    }
    let pdf = typst_pdf::pdf(&dokument, &optionen).map_err(|fehler| {
        fehler
            .iter()
            .map(|f| f.message.to_string())
            .collect::<Vec<_>>()
            .join("; ")
    })?;
    Ok((pdf, text))
}

/// XMP-Ergänzung für Factur-X 1.0, Profil EN 16931: die Eigenschaften …
const FX_BESCHREIBUNG: &str = r#"<rdf:Description xmlns:fx="urn:factur-x:pdfa:CrossIndustryDocument:invoice:1p0#" rdf:about=""><fx:DocumentType>INVOICE</fx:DocumentType><fx:DocumentFileName>factur-x.xml</fx:DocumentFileName><fx:Version>1.0</fx:Version><fx:ConformanceLevel>EN 16931</fx:ConformanceLevel></rdf:Description>"#;

/// … und ihr Erweiterungsschema (PDF/A verlangt es für jedes fremde Schema).
const FX_SCHEMA: &str = r#"<rdf:li rdf:parseType="Resource"><pdfaSchema:schema>Factur-X PDFA Extension Schema</pdfaSchema:schema><pdfaSchema:namespaceURI>urn:factur-x:pdfa:CrossIndustryDocument:invoice:1p0#</pdfaSchema:namespaceURI><pdfaSchema:prefix>fx</pdfaSchema:prefix><pdfaSchema:property><rdf:Seq><rdf:li rdf:parseType="Resource"><pdfaProperty:name>DocumentFileName</pdfaProperty:name><pdfaProperty:valueType>Text</pdfaProperty:valueType><pdfaProperty:category>external</pdfaProperty:category><pdfaProperty:description>The name of the embedded XML document</pdfaProperty:description></rdf:li><rdf:li rdf:parseType="Resource"><pdfaProperty:name>DocumentType</pdfaProperty:name><pdfaProperty:valueType>Text</pdfaProperty:valueType><pdfaProperty:category>external</pdfaProperty:category><pdfaProperty:description>The type of the hybrid document in capital letters, e.g. INVOICE or ORDER</pdfaProperty:description></rdf:li><rdf:li rdf:parseType="Resource"><pdfaProperty:name>Version</pdfaProperty:name><pdfaProperty:valueType>Text</pdfaProperty:valueType><pdfaProperty:category>external</pdfaProperty:category><pdfaProperty:description>The actual version of the standard applying to the embedded XML document</pdfaProperty:description></rdf:li><rdf:li rdf:parseType="Resource"><pdfaProperty:name>ConformanceLevel</pdfaProperty:name><pdfaProperty:valueType>Text</pdfaProperty:valueType><pdfaProperty:category>external</pdfaProperty:category><pdfaProperty:description>The conformance level of the embedded XML document</pdfaProperty:description></rdf:li></rdf:Seq></pdfaSchema:property></rdf:li>"#;

/// Fügt beides in das XMP von Typst ein.
fn xmp_ergaenzen(alt: &str) -> Result<String, String> {
    const BAG: &str = "</rdf:Bag></pdfaExtension:schemas>";
    let neu = match alt.find(BAG) {
        Some(i) => format!("{}{FX_SCHEMA}{}", &alt[..i], &alt[i..]),
        None => {
            let i = alt.find("</rdf:RDF>").ok_or("XMP ohne rdf:RDF")?;
            format!(
                "{}<rdf:Description rdf:about=\"\" xmlns:pdfaExtension=\"http://www.aiim.org/pdfa/ns/extension/\" xmlns:pdfaSchema=\"http://www.aiim.org/pdfa/ns/schema#\" xmlns:pdfaProperty=\"http://www.aiim.org/pdfa/ns/property#\"><pdfaExtension:schemas><rdf:Bag>{FX_SCHEMA}{BAG}</rdf:Description>{}",
                &alt[..i],
                &alt[i..]
            )
        }
    };
    let i = neu.find("</rdf:RDF>").ok_or("XMP ohne rdf:RDF")?;
    Ok(format!("{}{FX_BESCHREIBUNG}{}", &neu[..i], &neu[i..]))
}

fn finden(h: &[u8], n: &[u8]) -> Option<usize> {
    h.windows(n.len()).position(|w| w == n)
}

fn finden_letztes(h: &[u8], n: &[u8]) -> Option<usize> {
    h.windows(n.len()).rposition(|w| w == n)
}

/// Ergänzt die XMP-Metadaten um das Factur-X-Schema (inkrementelle
/// Aktualisierung nach ISO 32000-1 7.5.6: neues Metadaten-Objekt mit
/// derselben Nummer, neuer Querverweis-Abschnitt, Trailer mit `/Prev`).
pub fn facturx_xmp(pdf: &[u8]) -> Result<Vec<u8>, String> {
    let s = pdf;
    // Metadaten-Objekt aus dem Katalog.
    let m = finden(s, b"/Metadata ").ok_or("kein /Metadata im Katalog")?;
    let rest = &s[m + 10..];
    let ende = rest
        .iter()
        .position(|b| !b.is_ascii_digit())
        .ok_or("Metadaten-Verweis")?;
    let nr: u32 = std::str::from_utf8(&rest[..ende])
        .map_err(|e| e.to_string())?
        .parse()
        .map_err(|_| "Metadaten-Nummer")?;
    // Altes XMP lesen (Typst/krilla schreibt es unkomprimiert).
    let kopf = format!("\n{nr} 0 obj");
    let o = finden(s, kopf.as_bytes()).ok_or("Metadaten-Objekt fehlt")?;
    let st = o + finden(&s[o..], b"stream\n").ok_or("Metadaten-Strom")? + 7;
    let en = st + finden(&s[st..], b"\nendstream").ok_or("Metadaten-Stromende")?;
    let alt = std::str::from_utf8(&s[st..en]).map_err(|_| "XMP ist kein UTF-8")?;
    if alt.contains("urn:factur-x:pdfa") {
        return Err("XMP hat schon Factur-X-Angaben".into());
    }
    let neu = xmp_ergaenzen(alt)?;

    // Trailer und letzter Querverweis.
    let sx = finden_letztes(s, b"startxref").ok_or("startxref fehlt")?;
    let alt_xref: usize = std::str::from_utf8(&s[sx + 9..])
        .map_err(|e| e.to_string())?
        .split_whitespace()
        .next()
        .ok_or("startxref leer")?
        .parse()
        .map_err(|_| "startxref ungültig")?;
    let tr = finden_letztes(s, b"trailer").ok_or("kein klassischer Trailer")?;
    let a = tr + finden(&s[tr..], b"<<").ok_or("Trailer")?;
    let b = tr + finden_letztes(&s[tr..sx], b">>").ok_or("Trailerende")?;
    let trailer = std::str::from_utf8(&s[a + 2..b]).map_err(|_| "Trailer")?;
    let mut eintraege: Vec<String> = Vec::new();
    for schluessel in ["/Size", "/Root", "/Info", "/ID"] {
        let i = trailer
            .find(schluessel)
            .ok_or_else(|| format!("Trailer ohne {schluessel}"))?;
        let t = &trailer[i..];
        let bis = t[1..].find('/').map_or(t.len(), |j| j + 1);
        // /ID enthält keine '/', aber Hex-Strings in [ ]; bis zur schließenden Klammer.
        let wert = if schluessel == "/ID" {
            let e = t.find(']').ok_or("ID")?;
            &t[..=e]
        } else {
            &t[..bis]
        };
        eintraege.push(wert.trim().to_string());
    }

    let mut aus = s.to_vec();
    if !aus.ends_with(b"\n") {
        aus.push(b'\n');
    }
    let objekt_ab = aus.len();
    aus.extend_from_slice(
        format!(
            "{nr} 0 obj\n<<\n  /Type /Metadata\n  /Subtype /XML\n  /Length {}\n>>\nstream\n",
            neu.len()
        )
        .as_bytes(),
    );
    aus.extend_from_slice(neu.as_bytes());
    aus.extend_from_slice(b"\nendstream\nendobj\n");
    let xref_ab = aus.len();
    aus.extend_from_slice(
        format!(
            "xref\n0 1\n0000000000 65535 f\r\n{nr} 1\n{objekt_ab:010} 00000 n\r\ntrailer\n<<\n  {}\n  /Prev {alt_xref}\n>>\nstartxref\n{xref_ab}\n%%EOF\n",
            eintraege.join("\n  ")
        )
        .as_bytes(),
    );
    Ok(aus)
}
