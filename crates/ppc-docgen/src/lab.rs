// Co-author: OpenAI Codex. Typed layout settings, never executable template source.
use crate::{Art, Datei, beispiel};
use serde::{Deserialize, Serialize};
use uuid::Uuid;

#[derive(Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Layout {
    pub intro: String,
    pub note: String,
    pub color: String,
    pub size: u8,
}
pub const KINDS: [&str; 4] = ["invoice", "confirmation", "correction", "withdrawal"];
impl Layout {
    pub fn valid(&self) -> bool {
        matches!(
            self.color.as_str(),
            "#1f4e79" | "#126659" | "#50376e" | "#263746"
        ) && (10..=12).contains(&self.size)
            && [&self.intro, &self.note].iter().all(|text| {
                text.chars().count() <= 180
                    && !text.chars().any(|c| {
                        c.is_control()
                            || matches!(c,'\u{202a}'..='\u{202e}'|'\u{2066}'..='\u{2069}')
                    })
            })
    }
}
pub fn sample(name: &str, id: Uuid, layout: Option<&Layout>) -> Option<Datei> {
    if layout.is_some_and(|s| !s.valid()) {
        return None;
    }
    if name == "withdrawal" {
        return crate::pdf::withdrawal_layout(id, layout).ok();
    }
    let art = match name {
        "confirmation" => Art::Auftragsbestaetigung,
        "invoice" => Art::Rechnung,
        "correction" => Art::Gutschrift,
        _ => return None,
    };
    let mut sample = beispiel::alle().into_iter().find(|b| b.art == art)?;
    sample.hinweise.insert(
        0,
        if art == Art::Auftragsbestaetigung {
            format!("SHOPLAB · MUSTER · {}", id)
        } else {
            format!("SHOPLAB · TESTBELEG · NICHT BEZAHLEN · {}", id)
        },
    );
    if art != Art::Auftragsbestaetigung {
        let path =
            std::path::PathBuf::from(std::env::var_os("HOME")?).join("shoplab/secrets/sample-iban");
        let account = std::fs::read_to_string(path).ok()?;
        let iban = account.trim();
        let digits = iban.strip_prefix("AT")?;
        if digits.len() != 18
            || !digits.bytes().all(|c| c.is_ascii_digit())
            || !digits[2..].starts_with("20205")
        {
            return None;
        }
        let check = format!("{}1029{}", &digits[2..], &digits[..2]);
        if check.parse::<u128>().ok()? % 97 != 1 {
            return None;
        }
        sample.verkaeufer.iban = iban
            .as_bytes()
            .chunks(4)
            .map(|p| String::from_utf8_lossy(p))
            .collect::<Vec<_>>()
            .join(" ");
        sample.verkaeufer.bank = "Sparkasse Baden".into();
        sample.verkaeufer.bic.clear();
    }
    Some(crate::render_document(&sample, false, layout).ok()?.pdf)
}
