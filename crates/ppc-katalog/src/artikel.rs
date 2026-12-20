// Co-author: OpenAI Codex
//! Articles, manufacturers and groups of articles (ShopPlan, chap. 05 Schema `katalog`, Kap. 07).
//!
//! The GTIN test and the manufacturer's specifications for CRADiPa are available `ppc-cradipa` (no
//! second code for this): [`Hersteller::als_akteur`] provides the actor for the data envelope CCE
//! (SD-04).

use ppc_cradipa::cce::Akteur;
use ppc_preis::kalkulation::{Regel, Rundung};
use ppc_preis::{Betrag, Bp};

/// Mengengerüst (Wolfgang 5.12.2026). Keine harte Grenze, aber darauf sind
/// Tests und Abfragen ausgelegt; darüber warnt die Admin-App.
pub const MENGENGERUEST_ARTIKEL: usize = 1000;
/// Up to 10 price updates per day from distributors.
pub const MENGENGERUEST_PREISUPDATES_JE_TAG: usize = 10;

/// `A-000001` … `A-999999`.
pub fn artikelnummer_gueltig(n: &str) -> bool {
    n.len() == 8 && n.starts_with("A-") && n[2..].bytes().all(|b| b.is_ascii_digit())
}

/// Supplier, manufacturer, group identification code: `a-z0-9-`, 1 to 40 characters.
pub fn kennung_gueltig(k: &str) -> bool {
    let b = k.as_bytes();
    !b.is_empty()
        && b.len() <= 40
        && (b[0].is_ascii_lowercase() || b[0].is_ascii_digit())
        && b.iter()
            .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || *c == b'-')
}

fn text_ok(feld: &str, t: &str, max: usize, f: &mut Vec<String>) {
    let n = t.chars().count();
    if n == 0 || n > max {
        f.push(format!("{feld}: 1 bis {max} Zeichen"));
    }
    if t.chars().any(|c| c.is_control() && c != '\n') {
        f.push(format!("{feld}: Steuerzeichen"));
    }
}

/// Manufacturer with the information according to GPSR Art. 19.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Hersteller {
    pub id: String,
    pub name: String,
    pub marke: Option<String>,
    pub land: String,
    pub postanschrift: Option<String>,
    pub email: Option<String>,
    pub eu_verantwortlich: Option<EuVerantwortlich>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EuVerantwortlich {
    pub name: String,
    pub land: String,
    pub postanschrift: Option<String>,
    pub email: Option<String>,
}

impl Hersteller {
    pub fn pruefen(&self) -> Result<(), Vec<String>> {
        let mut f = Vec::new();
        if !kennung_gueltig(&self.id) {
            f.push(format!("Kennung {:?} ungültig", self.id));
        }
        text_ok("Name", &self.name, 200, &mut f);
        if self.land.len() != 2 || !self.land.bytes().all(|b| b.is_ascii_uppercase()) {
            f.push("Land: zwei Großbuchstaben (ISO 3166)".into());
        }
        if f.is_empty() { Ok(()) } else { Err(f) }
    }

    /// CCE envelope (CRADiPa SD-04) actor.
    pub fn als_akteur(&self) -> Akteur {
        Akteur {
            name: self.name.clone(),
            country_iso2: self.land.clone(),
            postal_address: self.postanschrift.clone(),
            electronic_address: self.email.clone(),
            eubw_did: None,
        }
    }

    pub fn eu_akteur(&self) -> Option<Akteur> {
        self.eu_verantwortlich.as_ref().map(|e| Akteur {
            name: e.name.clone(),
            country_iso2: e.land.clone(),
            postal_address: e.postanschrift.clone(),
            electronic_address: e.email.clone(),
            eubw_did: None,
        })
    }
}

/// Article group with calculation rule.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Gruppe {
    pub id: String,
    pub name: String,
    pub aufschlag: Bp,
    pub rabatt: Bp,
    pub mindestaufschlag: Bp,
    pub ust: Bp,
    pub rundung: Rundung,
}

/// An article on how it is created.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Artikel {
    pub artikelnummer: String,
    pub gtin: Option<String>,
    pub hersteller_id: String,
    /// Manufacturer's number (MPN).
    pub mpn: Option<String>,
    pub name: String,
    pub beschreibung: String,
    pub gruppe_id: String,
    /// the difference in the premium; `None` = group.
    pub aufschlag: Option<Bp>,
    pub produktrabatt: Bp,
    /// Deviating minimum premium; `None` = group.
    pub mindestaufschlag: Option<Bp>,
    pub zoll: Betrag,
    pub paketabgabe: Betrag,
}

impl Artikel {
    pub fn pruefen(&self) -> Result<(), Vec<String>> {
        let mut f = Vec::new();
        if !artikelnummer_gueltig(&self.artikelnummer) {
            f.push(format!(
                "Artikelnummer {:?}: Form A-000001",
                self.artikelnummer
            ));
        }
        if let Some(g) = &self.gtin
            && !ppc_cradipa::gtin_gueltig(g)
        {
            f.push(format!("GTIN {g} ungültig (Prüfziffer)"));
        }
        if self.gtin.is_none() && self.mpn.is_none() {
            f.push("GTIN oder Herstellernummer nötig (Zuordnung, Kap. 07)".into());
        }
        if let Some(m) = &self.mpn {
            text_ok("Herstellernummer", m, 80, &mut f);
        }
        if !kennung_gueltig(&self.hersteller_id) {
            f.push("Hersteller-Kennung ungültig".into());
        }
        if !kennung_gueltig(&self.gruppe_id) {
            f.push("Gruppen-Kennung ungültig".into());
        }
        text_ok("Name", &self.name, 200, &mut f);
        if self.beschreibung.chars().count() > 20_000 {
            f.push("Beschreibung: höchstens 20 000 Zeichen".into());
        }
        if !(0..=9_000).contains(&self.produktrabatt.0) {
            f.push("Produktrabatt 0 bis 90 %".into());
        }
        if self.zoll.0 < 0 || self.paketabgabe.0 < 0 {
            f.push("Zoll und Paketabgabe nicht negativ".into());
        }
        if f.is_empty() { Ok(()) } else { Err(f) }
    }

    /// Calculation rule: Article values before group values.
    pub fn regel(&self, g: &Gruppe) -> Regel {
        Regel {
            aufschlag: self.aufschlag.unwrap_or(g.aufschlag),
            produktrabatt: self.produktrabatt,
            gruppenrabatt: g.rabatt,
            mindestaufschlag: self.mindestaufschlag.unwrap_or(g.mindestaufschlag),
            ust: g.ust,
            rundung: g.rundung,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    pub(crate) fn artikel() -> Artikel {
        Artikel {
            artikelnummer: "A-000001".into(),
            gtin: Some("4043619838691".into()),
            hersteller_id: "lenovo".into(),
            mpn: Some("21KS0012GE".into()),
            name: "ThinkPad T14 Gen 5".into(),
            beschreibung: String::new(),
            gruppe_id: "notebooks".into(),
            aufschlag: None,
            produktrabatt: Bp(0),
            mindestaufschlag: None,
            zoll: Betrag(0),
            paketabgabe: Betrag(0),
        }
    }

    #[test]
    fn pruefung() {
        assert!(artikel().pruefen().is_ok());
        let mut a = artikel();
        a.artikelnummer = "A-1".into();
        a.gtin = Some("4043619838692".into());
        a.name = String::new();
        a.produktrabatt = Bp(9_500);
        let f = a.pruefen().unwrap_err();
        assert_eq!(f.len(), 4, "{f:?}");
        let mut a = artikel();
        a.gtin = None;
        a.mpn = None;
        assert!(a.pruefen().is_err());
        assert!(kennung_gueltig("api-distribution"));
        assert!(!kennung_gueltig("-x"));
        assert!(!kennung_gueltig("Gross"));
    }

    #[test]
    fn regel_artikel_vor_gruppe() {
        let g = Gruppe {
            id: "notebooks".into(),
            name: "Notebooks".into(),
            aufschlag: Bp(1200),
            rabatt: Bp(100),
            mindestaufschlag: Bp(600),
            ust: ppc_preis::UST_AT,
            rundung: Rundung::Neun90,
        };
        let mut a = artikel();
        assert_eq!(a.regel(&g).aufschlag, Bp(1200));
        a.aufschlag = Some(Bp(900));
        a.mindestaufschlag = Some(Bp(700));
        let r = a.regel(&g);
        assert_eq!(
            (r.aufschlag, r.mindestaufschlag, r.gruppenrabatt),
            (Bp(900), Bp(700), Bp(100))
        );
    }

    #[test]
    fn hersteller_als_akteur() {
        let h = Hersteller {
            id: "lenovo".into(),
            name: "Lenovo PC HK Limited".into(),
            marke: Some("Lenovo".into()),
            land: "HK".into(),
            postanschrift: Some("23/F Lincoln House, Hongkong".into()),
            email: None,
            eu_verantwortlich: Some(EuVerantwortlich {
                name: "Lenovo Global Technology Germany GmbH".into(),
                land: "DE".into(),
                postanschrift: None,
                email: None,
            }),
        };
        assert!(h.pruefen().is_ok());
        assert_eq!(h.als_akteur().country_iso2, "HK");
        assert_eq!(h.eu_akteur().unwrap().country_iso2, "DE");
    }
}
