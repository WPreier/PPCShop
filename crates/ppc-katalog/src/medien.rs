//! Medien je Artikel: bis zu 10 Bilder und eine 3D-Ansicht (Eckdaten 5.12.2026).
//!
//! Der Dateityp wird aus den ersten Bytes erkannt, nie aus Dateiname oder
//! angegebenem MIME-Typ (Kap. 14: Eingaben von außen sind nicht vertrauenswürdig).
//! Erlaubt sind AVIF, WebP, JPEG und PNG für Bilder und glTF-Binär (GLB,
//! Version 2) für die 3D-Ansicht. Die Datei wird inhaltsadressiert abgelegt
//! (`medien/<sha256>.<endung>`); ihr Hash steht im Journal (ARTIKEL_GEAENDERT)
//! und geht so ins Tagessiegel.

use sha2::{Digest, Sha256};

pub const MAX_BILDER: usize = 10;
pub const MAX_MODELLE_3D: usize = 1;
pub const MAX_BILD_BYTES: usize = 10 * 1024 * 1024;
pub const MAX_3D_BYTES: usize = 50 * 1024 * 1024;
/// Kleinste Kantenlänge eines Bildes (Produktseite mit Zoom).
pub const MIN_KANTE: u32 = 200;
pub const MAX_KANTE: u32 = 10_000;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Art {
    Bild,
    Modell3d,
}

impl Art {
    pub fn als_text(self) -> &'static str {
        match self {
            Art::Bild => "bild",
            Art::Modell3d => "modell_3d",
        }
    }
}

/// Erkanntes Format.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Format {
    pub art: Art,
    pub mime: &'static str,
    pub endung: &'static str,
    /// Breite × Höhe, wenn aus dem Kopf lesbar (nicht bei AVIF und GLB).
    pub masse: Option<(u32, u32)>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Medium {
    pub art: Art,
    /// 1 bis 10 bei Bildern, 1 bei der 3D-Ansicht.
    pub position: u8,
    pub sha256: [u8; 32],
    pub mime: &'static str,
    pub endung: &'static str,
    pub bytes: u32,
    pub masse: Option<(u32, u32)>,
    /// Alternativtext (Barrierefreiheit, BaFG); Pflicht.
    pub alt_text: String,
}

fn u16be(b: &[u8], i: usize) -> Option<u32> {
    Some(u32::from(*b.get(i)?) << 8 | u32::from(*b.get(i + 1)?))
}

fn u32be(b: &[u8], i: usize) -> Option<u32> {
    Some(u32::from_be_bytes(b.get(i..i + 4)?.try_into().ok()?))
}

fn u32le(b: &[u8], i: usize) -> Option<u32> {
    Some(u32::from_le_bytes(b.get(i..i + 4)?.try_into().ok()?))
}

fn u24le(b: &[u8], i: usize) -> Option<u32> {
    let s = b.get(i..i + 3)?;
    Some(u32::from(s[0]) | u32::from(s[1]) << 8 | u32::from(s[2]) << 16)
}

fn png_masse(b: &[u8]) -> Option<(u32, u32)> {
    (b.get(12..16)? == b"IHDR").then_some(())?;
    Some((u32be(b, 16)?, u32be(b, 20)?))
}

fn jpeg_masse(b: &[u8]) -> Option<(u32, u32)> {
    let mut i = 2;
    while i + 4 <= b.len() {
        if b[i] != 0xFF {
            return None;
        }
        let m = b[i + 1];
        if m == 0xFF {
            i += 1;
            continue;
        }
        if m == 0xD9 || m == 0xDA {
            return None;
        }
        let laenge = usize::try_from(u16be(b, i + 2)?).ok()?;
        if laenge < 2 {
            return None;
        }
        if matches!(m, 0xC0..=0xCF) && !matches!(m, 0xC4 | 0xC8 | 0xCC) {
            return Some((u16be(b, i + 7)?, u16be(b, i + 5)?));
        }
        i += 2 + laenge;
    }
    None
}

fn webp_masse(b: &[u8]) -> Option<(u32, u32)> {
    match b.get(12..16)? {
        b"VP8 " => Some((u16be_le(b, 26)? & 0x3FFF, u16be_le(b, 28)? & 0x3FFF)),
        b"VP8L" => {
            let s = b.get(21..25)?;
            let w = 1 + (u32::from(s[0]) | (u32::from(s[1]) & 0x3F) << 8);
            let h =
                1 + (u32::from(s[1]) >> 6 | u32::from(s[2]) << 2 | (u32::from(s[3]) & 0x0F) << 10);
            Some((w, h))
        }
        b"VP8X" => Some((1 + u24le(b, 24)?, 1 + u24le(b, 27)?)),
        _ => None,
    }
}

fn u16be_le(b: &[u8], i: usize) -> Option<u32> {
    Some(u32::from(*b.get(i)?) | u32::from(*b.get(i + 1)?) << 8)
}

/// Erkennt das Format an den ersten Bytes.
pub fn erkennen(b: &[u8]) -> Result<Format, String> {
    let f = |art, mime, endung, masse| Format {
        art,
        mime,
        endung,
        masse,
    };
    if b.starts_with(b"\x89PNG\r\n\x1a\n") {
        let m = png_masse(b).ok_or("PNG ohne gültigen IHDR-Block")?;
        return Ok(f(Art::Bild, "image/png", "png", Some(m)));
    }
    if b.starts_with(&[0xFF, 0xD8, 0xFF]) {
        let m = jpeg_masse(b).ok_or("JPEG ohne lesbaren SOF-Block")?;
        return Ok(f(Art::Bild, "image/jpeg", "jpg", Some(m)));
    }
    if b.len() >= 16 && &b[0..4] == b"RIFF" && &b[8..12] == b"WEBP" {
        let m = webp_masse(b).ok_or("WebP ohne lesbaren Kopf")?;
        return Ok(f(Art::Bild, "image/webp", "webp", Some(m)));
    }
    if b.len() >= 12 && &b[4..8] == b"ftyp" && matches!(&b[8..12], b"avif" | b"avis") {
        return Ok(f(Art::Bild, "image/avif", "avif", None));
    }
    if b.starts_with(b"glTF") {
        if u32le(b, 4) != Some(2) {
            return Err("GLB: nur Version 2".into());
        }
        if u32le(b, 8).and_then(|l| usize::try_from(l).ok()) != Some(b.len()) {
            return Err("GLB: Längenangabe passt nicht zur Datei".into());
        }
        return Ok(f(Art::Modell3d, "model/gltf-binary", "glb", None));
    }
    Err("Format nicht erlaubt (AVIF, WebP, JPEG, PNG oder GLB 2.0)".into())
}

impl Medium {
    /// Prüft die Datei und bildet den Eintrag. `art` ist, was der Admin
    /// hochladen wollte; die Bytes müssen dazu passen.
    pub fn aus_datei(
        art: Art,
        position: u8,
        daten: &[u8],
        alt_text: &str,
    ) -> Result<Medium, String> {
        let f = erkennen(daten)?;
        if f.art != art {
            return Err(format!(
                "Datei ist {}, erwartet {}",
                f.art.als_text(),
                art.als_text()
            ));
        }
        let max = match art {
            Art::Bild => MAX_BILD_BYTES,
            Art::Modell3d => MAX_3D_BYTES,
        };
        if daten.len() > max {
            return Err(format!("Datei größer als {} MiB", max / 1024 / 1024));
        }
        if let Some((w, h)) = f.masse
            && (w < MIN_KANTE || h < MIN_KANTE || w > MAX_KANTE || h > MAX_KANTE)
        {
            return Err(format!(
                "Bildgröße {w}×{h}: jede Kante {MIN_KANTE} bis {MAX_KANTE} Pixel"
            ));
        }
        let alt = alt_text.trim();
        if alt.is_empty() || alt.chars().count() > 300 || alt.chars().any(char::is_control) {
            return Err("Alternativtext: 1 bis 300 Zeichen ohne Steuerzeichen".into());
        }
        Ok(Medium {
            art,
            position,
            sha256: Sha256::digest(daten).into(),
            mime: f.mime,
            endung: f.endung,
            bytes: u32::try_from(daten.len()).map_err(|_| "Datei zu groß")?,
            masse: f.masse,
            alt_text: alt.to_string(),
        })
    }

    /// Ablagename, inhaltsadressiert.
    pub fn dateiname(&self) -> String {
        format!("{}.{}", hex::encode(self.sha256), self.endung)
    }
}

/// Prüft die ganze Medienliste eines Artikels.
pub fn liste_pruefen(m: &[Medium]) -> Result<(), String> {
    let bilder: Vec<_> = m.iter().filter(|x| x.art == Art::Bild).collect();
    let modelle: Vec<_> = m.iter().filter(|x| x.art == Art::Modell3d).collect();
    if bilder.len() > MAX_BILDER {
        return Err(format!("{} Bilder, höchstens {MAX_BILDER}", bilder.len()));
    }
    if modelle.len() > MAX_MODELLE_3D {
        return Err("höchstens eine 3D-Ansicht".into());
    }
    if modelle.iter().any(|x| x.position != 1) {
        return Err("3D-Ansicht hat Position 1".into());
    }
    let mut pos: Vec<u8> = bilder.iter().map(|x| x.position).collect();
    pos.sort_unstable();
    let erwartet: Vec<u8> = (1..=u8::try_from(pos.len()).unwrap_or(u8::MAX)).collect();
    if pos != erwartet {
        return Err(format!(
            "Bildpositionen müssen 1 bis {} lückenlos sein",
            pos.len()
        ));
    }
    Ok(())
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;

    /// Kleinste gültige Köpfe (der Rest der Datei ist für die Erkennung egal).
    pub(crate) fn png(w: u32, h: u32) -> Vec<u8> {
        let mut v = b"\x89PNG\r\n\x1a\n\x00\x00\x00\x0dIHDR".to_vec();
        v.extend_from_slice(&w.to_be_bytes());
        v.extend_from_slice(&h.to_be_bytes());
        v.extend_from_slice(&[8, 6, 0, 0, 0, 0, 0, 0, 0]);
        v
    }

    fn jpeg(w: u16, h: u16) -> Vec<u8> {
        let mut v = vec![
            0xFF, 0xD8, 0xFF, 0xE0, 0x00, 0x04, 0x00, 0x00, 0xFF, 0xC0, 0x00, 0x11, 8,
        ];
        v.extend_from_slice(&h.to_be_bytes());
        v.extend_from_slice(&w.to_be_bytes());
        v.extend_from_slice(&[3; 12]);
        v
    }

    pub(crate) fn glb() -> Vec<u8> {
        let mut v = b"glTF".to_vec();
        v.extend_from_slice(&2u32.to_le_bytes());
        v.extend_from_slice(&20u32.to_le_bytes());
        v.extend_from_slice(&[0; 8]);
        v
    }

    #[test]
    fn formate_aus_den_bytes() {
        assert_eq!(erkennen(&png(800, 600)).unwrap().masse, Some((800, 600)));
        let j = erkennen(&jpeg(1024, 768)).unwrap();
        assert_eq!((j.mime, j.masse), ("image/jpeg", Some((1024, 768))));
        let mut webp = b"RIFF\0\0\0\0WEBPVP8X\x0a\0\0\0\0\0\0\0".to_vec();
        webp.extend_from_slice(&[0x1F, 0x03, 0x00, 0x57, 0x02, 0x00]); // 800 × 600
        assert_eq!(erkennen(&webp).unwrap().masse, Some((800, 600)));
        let avif = b"\0\0\0\x1cftypavif\0\0\0\0".to_vec();
        assert_eq!(erkennen(&avif).unwrap().mime, "image/avif");
        assert_eq!(erkennen(&glb()).unwrap().art, Art::Modell3d);
        // Getarnte Dateien und Fremdformate.
        assert!(erkennen(b"<svg xmlns=...>").is_err());
        assert!(erkennen(b"GIF89a").is_err());
        assert!(erkennen(b"%PDF-1.7").is_err());
        let mut kaputt = glb();
        kaputt.push(0);
        assert!(erkennen(&kaputt).is_err());
        assert!(erkennen(&[0xFF, 0xD8, 0xFF, 0xD9]).is_err());
    }

    #[test]
    fn medium_regeln() {
        let m = Medium::aus_datei(Art::Bild, 1, &png(800, 600), "Vorderansicht").unwrap();
        assert!(m.dateiname().ends_with(".png"));
        assert_eq!(m.dateiname().len(), 64 + 4);
        assert!(Medium::aus_datei(Art::Bild, 1, &png(100, 600), "x").is_err());
        assert!(Medium::aus_datei(Art::Bild, 1, &png(800, 600), "  ").is_err());
        assert!(Medium::aus_datei(Art::Modell3d, 1, &png(800, 600), "x").is_err());
        assert!(Medium::aus_datei(Art::Bild, 1, &glb(), "x").is_err());
    }

    #[test]
    fn zehn_bilder_und_ein_modell() {
        let bild = |p| Medium::aus_datei(Art::Bild, p, &png(800, 600), "Ansicht").unwrap();
        let mut v: Vec<Medium> = (1..=10).map(bild).collect();
        v.push(Medium::aus_datei(Art::Modell3d, 1, &glb(), "3D").unwrap());
        assert!(liste_pruefen(&v).is_ok());
        let mut elf = v.clone();
        elf.push(bild(11));
        assert!(liste_pruefen(&elf).is_err());
        let mut zwei_3d = v.clone();
        zwei_3d.push(Medium::aus_datei(Art::Modell3d, 1, &glb(), "3D").unwrap());
        assert!(liste_pruefen(&zwei_3d).is_err());
        let luecke = vec![bild(1), bild(3)];
        assert!(liste_pruefen(&luecke).is_err());
    }
}
