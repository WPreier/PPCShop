// Co-author: OpenAI Codex
//! Data processed for the Typest template. All figures are **here** Formatted in Rust, so that PDF
//! text and XML come from the same sums and the template only sets (no invoice in Typest).

use jiff::civil::Date;
use serde::Serialize;

use crate::modell::{Art, Beleg, Partei, Zahlart};
use crate::rechnen::{Summen, euro, menge_text, prozent_text};

/// Date of receipt: `15.01.2027`.
pub fn datum(d: Date) -> String {
    d.strftime("%d.%m.%Y").to_string()
}

/// Unit for the document (UN/ECE Rec. 20).
pub fn einheit(code: &str) -> &str {
    match code {
        "H87" | "C62" => "Stk.",
        "HUR" => "Std.",
        "DAY" => "Tag",
        "MON" => "Monat",
        "ANN" => "Jahr",
        "KGM" => "kg",
        "MTR" => "m",
        "LS" => "pauschal",
        andere => andere,
    }
}

#[derive(Debug, Serialize)]
pub struct Anschrift {
    pub zeilen: Vec<String>,
    pub uid: String,
}

fn anschrift(p: &Partei) -> Anschrift {
    let mut zeilen = vec![p.name.clone()];
    if !p.zusatz.is_empty() {
        zeilen.push(p.zusatz.clone());
    }
    zeilen.push(p.strasse.clone());
    let ort = format!("{} {}", p.plz, p.ort);
    zeilen.push(ort);
    if p.land != "AT" {
        zeilen.push(crate::land_name(&p.land).to_uppercase());
    }
    Anschrift {
        zeilen,
        uid: p.uid.clone().unwrap_or_default(),
    }
}

#[derive(Debug, Serialize)]
pub struct Zeile {
    pub nr: String,
    pub artikelnummer: String,
    pub bezeichnung: String,
    pub zusatz: Vec<String>,
    pub menge: String,
    pub einheit: String,
    pub einzelpreis: String,
    pub rabatt: String,
    pub betrag: String,
    pub steuer: String,
}

#[derive(Debug, Serialize)]
pub struct Paar {
    pub text: String,
    pub wert: String,
}

#[derive(Debug, Serialize)]
pub struct Posten {
    pub nummer: String,
    pub datum: String,
    pub faellig: String,
    pub offen: String,
}

#[derive(Debug, Serialize)]
pub struct Ansicht {
    pub art: Art,
    pub titel: String,
    pub nummer: String,
    pub datum: String,
    pub jahr: i16,
    pub monat: i8,
    pub tag: i8,
    pub absender: String,
    pub verkaeufer: Anschrift,
    pub kaeufer: Anschrift,
    pub lieferadresse: Option<Anschrift>,
    /// Right column in mind: customer number, reference, date of performance ...
    pub kopf: Vec<Paar>,
    pub einleitung: String,
    pub mit_preisen: bool,
    pub zeilen: Vec<Zeile>,
    pub summen: Vec<Paar>,
    pub zahlbar_text: String,
    pub zahlbar: String,
    pub vermerke: Vec<String>,
    pub zahlung: Vec<String>,
    pub zahlungsreferenz: String,
    pub zahlungsreferenz_gruppiert: String,
    pub zahlcode: bool,
    /// Request for payment with reference (not for delivery note, offer, credit).
    pub zahlhinweis: bool,
    pub posten: Vec<Posten>,
    pub hinweise: Vec<String>,
    pub fuss: Vec<Vec<String>>,
    pub eingebettet: Vec<String>,
    pub vorlage: String,
}

pub fn bauen(
    b: &Beleg,
    s: &Summen,
    zahlcode: bool,
    eingebettet: Vec<String>,
    vorlage: &str,
) -> Ansicht {
    let v = &b.verkaeufer;
    let p = &v.partei;
    let mut kopf = Vec::new();
    let mut paar = |t: &str, w: String| {
        if !w.is_empty() {
            kopf.push(Paar {
                text: t.into(),
                wert: w,
            })
        }
    };
    paar(&format!("{}-Nr.", titel(b)), b.nummer.clone());
    paar("Datum", datum(b.datum));
    paar(
        "Kundennummer",
        b.kaeufer.kennung.clone().unwrap_or_default(),
    );
    paar(
        "Ihre Referenz",
        b.kunden_referenz.clone().unwrap_or_default(),
    );
    if let Some(z) = b.leistungszeitraum {
        paar(
            "Leistungszeitraum",
            format!("{} – {}", datum(z.von), datum(z.bis)),
        );
    } else if let Some(d) = b.leistungsdatum {
        paar(
            if b.art == Art::Lieferschein {
                "Lieferdatum"
            } else {
                "Liefer-/Leistungsdatum"
            },
            datum(d),
        );
    }
    for r in &b.bezug {
        paar("Bezug", format!("{} vom {}", r.nummer, datum(r.datum)));
    }
    if let Some(g) = b.gueltig_bis {
        paar("Gültig bis", datum(g));
    }
    if let Some(u) = &b.kaeufer.uid {
        paar("Ihre UID", u.clone());
    }

    let einleitung = match b.art {
        Art::Rechnung => {
            "Vielen Dank für Ihren Auftrag. Wir berechnen Ihnen folgende Leistungen.".into()
        }
        Art::Gutschrift => {
            let r = b
                .bezug
                .first()
                .map(|r| format!(" zur Rechnung {} vom {}", r.nummer, datum(r.datum)))
                .unwrap_or_default();
            format!("Wir erstatten Ihnen{r} den folgenden Betrag.")
        }
        Art::Lieferschein => "Wir liefern Ihnen:".into(),
        Art::Auftragsbestaetigung => {
            "Vielen Dank für Ihre Bestellung. Wir bestätigen Ihnen folgende Artikel und Preise."
                .into()
        }
        Art::Angebot => "Wir bieten Ihnen freibleibend an:".into(),
        Art::Mahnung => {
            let st = b.mahnung.as_ref().map_or(1, |m| m.stufe);
            if st <= 1 {
                "Für die folgenden Rechnungen haben wir noch keinen Zahlungseingang verbucht."
                    .into()
            } else {
                format!(
                    "{}. Mahnung: Leider haben wir trotz unserer Erinnerung noch keine Zahlung erhalten. Bitte überweisen Sie den offenen Betrag umgehend:",
                    st
                )
            }
        }
    };

    let zeilen = b
        .positionen
        .iter()
        .zip(&s.zeilen)
        .map(|(p, z)| {
            let mut zusatz = Vec::new();
            if let Some(zr) = p.zeitraum {
                zusatz.push(format!("Zeitraum {} – {}", datum(zr.von), datum(zr.bis)));
            }
            if !p.seriennummern.is_empty() {
                zusatz.push(format!("Seriennummer: {}", p.seriennummern.join(", ")));
            }
            if p.rabatt != 0 && b.art.mit_preisen() {
                let g = if p.rabatt_grund.is_empty() {
                    "Rabatt"
                } else {
                    &p.rabatt_grund
                };
                zusatz.push(format!("{g}: − {} €", euro(p.rabatt)));
            }
            Zeile {
                nr: p.nr.to_string(),
                artikelnummer: p.artikelnummer.clone(),
                bezeichnung: p.bezeichnung.clone(),
                zusatz,
                menge: menge_text(p.menge),
                einheit: einheit(&p.einheit).into(),
                einzelpreis: euro(p.einzelpreis),
                rabatt: euro(p.rabatt),
                betrag: euro(z.betrag),
                steuer: if p.steuer.kategorie.mit_satz() {
                    format!("{} %", prozent_text(p.steuer.satz))
                } else {
                    p.steuer.kategorie.code().into()
                },
            }
        })
        .collect();

    let mut summen = Vec::new();
    let mut vermerke = Vec::new();
    let (zahlbar_text, zahlbar);
    if b.art == Art::Mahnung {
        if let Some(m) = &b.mahnung {
            let offen: i64 = m.posten.iter().map(|p| p.offen).sum();
            summen.push(Paar {
                text: "Offene Beträge".into(),
                wert: euro(offen),
            });
            if m.spesen != 0 {
                summen.push(Paar {
                    text: "Mahnspesen".into(),
                    wert: euro(m.spesen),
                });
            }
            if m.zinsen != 0 {
                summen.push(Paar {
                    text: "Verzugszinsen".into(),
                    wert: euro(m.zinsen),
                });
            }
        }
        zahlbar_text = "Zu zahlen".to_string();
        zahlbar = euro(s.zahlbar);
    } else {
        summen.push(Paar {
            text: "Summe netto".into(),
            wert: euro(s.netto),
        });
        for t in &s.steuern {
            let text = if t.steuer.kategorie.mit_satz() {
                format!(
                    "USt {} % von {} €",
                    prozent_text(t.steuer.satz),
                    euro(t.basis)
                )
            } else {
                format!(
                    "USt 0 % ({}) von {} €",
                    t.steuer.kategorie.code(),
                    euro(t.basis)
                )
            };
            summen.push(Paar {
                text,
                wert: euro(t.betrag),
            });
            if let Some(v) = t.steuer.kategorie.vermerk() {
                vermerke.push(v.to_string());
            }
        }
        summen.push(Paar {
            text: "Summe brutto".into(),
            wert: euro(s.brutto),
        });
        if s.bezahlt != 0 {
            summen.push(Paar {
                text: "bereits bezahlt".into(),
                wert: format!("− {}", euro(s.bezahlt)),
            });
        }
        zahlbar_text = match b.art {
            Art::Gutschrift => "Gutschriftsbetrag",
            Art::Angebot => "Angebotssumme",
            Art::Auftragsbestaetigung => "Auftragssumme",
            _ => "Zu zahlen",
        }
        .to_string();
        zahlbar = euro(s.zahlbar);
    }
    if vermerke
        .iter()
        .any(|v| v.contains("innergemeinschaftliche"))
    {
        vermerke.push(format!(
            "UID Lieferant: {}, UID Empfänger: {}",
            p.uid.clone().unwrap_or_default(),
            b.kaeufer.uid.clone().unwrap_or_default()
        ));
    }

    let mut zahlung = Vec::new();
    if let Some(z) = &b.zahlung {
        zahlung.push(crate::zahlungstext(b, s));
        if b.art != Art::Gutschrift && s.zahlbar > 0 {
            match z.zahlart {
                Zahlart::Ueberweisung => {
                    zahlung.push(format!(
                        "Empfänger: {} · IBAN {}{}",
                        p.name,
                        v.iban,
                        if b.payment_bic().is_empty() {
                            String::new()
                        } else {
                            format!(", BIC {}", b.payment_bic())
                        }
                    ));
                }
                Zahlart::Lastschrift => {
                    let iban = z
                        .kunden_iban
                        .as_deref()
                        .unwrap_or_default()
                        .replace(' ', "");
                    let kurz = if iban.len() > 8 {
                        format!("{} … {}", &iban[..4], &iban[iban.len() - 4..])
                    } else {
                        iban
                    };
                    zahlung.push(format!(
                        "Wir buchen den Betrag am {} per SEPA-Lastschrift von Ihrem Konto {} ab (Mandat {}, Gläubiger-ID {}).",
                        datum(z.faellig),
                        kurz,
                        z.mandat.as_deref().unwrap_or_default(),
                        z.glaeubiger_id.as_deref().unwrap_or_default()
                    ));
                }
                Zahlart::Karte => {}
            }
        }
    }
    let referenz = crate::zahlungsreferenz(&b.nummer).unwrap_or_default();
    let gruppiert = b
        .nummer
        .parse::<ppc_beleg::Belegnummer>()
        .map(|n| n.zahlungsreferenz_gruppiert())
        .unwrap_or_default();

    let posten = b
        .mahnung
        .iter()
        .flat_map(|m| &m.posten)
        .map(|o| Posten {
            nummer: o.nummer.clone(),
            datum: datum(o.datum),
            faellig: datum(o.faellig),
            offen: euro(o.offen),
        })
        .collect();

    let absender = format!("{} · {} · {} {}", p.name, p.strasse, p.plz, p.ort);
    let mut spalte1 = vec![
        p.name.clone(),
        p.strasse.clone(),
        format!("{} {}", p.plz, p.ort),
    ];
    if !v.telefon.is_empty() {
        spalte1.push(format!("Tel. {}", v.telefon));
    }
    let mut spalte2 = Vec::new();
    if let Some(u) = &p.uid {
        spalte2.push(format!("UID {u}"));
    }
    spalte2.extend(v.fuss.iter().cloned());
    let mut spalte3 = Vec::new();
    if b.art != Art::Auftragsbestaetigung {
        if !v.bank.is_empty() {
            spalte3.push(v.bank.clone());
        }
        spalte3.push(format!("IBAN {}", v.iban));
        if !b.payment_bic().is_empty() {
            spalte3.push(format!("BIC {}", b.payment_bic()));
        }
    }
    if let Some(m) = &p.email {
        spalte3.push(m.clone());
    }
    if !v.web.is_empty() {
        spalte3.push(v.web.clone());
    }

    Ansicht {
        art: b.art,
        titel: titel(b).into(),
        nummer: b.nummer.clone(),
        datum: datum(b.datum),
        jahr: b.datum.year(),
        monat: b.datum.month(),
        tag: b.datum.day(),
        absender,
        verkaeufer: anschrift(p),
        kaeufer: anschrift(&b.kaeufer),
        lieferadresse: b.lieferadresse.as_ref().map(anschrift),
        kopf,
        einleitung,
        mit_preisen: b.art.mit_preisen(),
        zeilen,
        summen,
        zahlbar_text,
        zahlbar,
        vermerke,
        zahlung,
        zahlungsreferenz: if b.art == Art::Auftragsbestaetigung {
            String::new()
        } else {
            referenz
        },
        zahlungsreferenz_gruppiert: if b.art == Art::Auftragsbestaetigung {
            String::new()
        } else {
            gruppiert
        },
        zahlcode,
        zahlhinweis: b.art.mit_zahlcode() && s.zahlbar > 0,
        posten,
        hinweise: b.hinweise.clone(),
        fuss: vec![spalte1, spalte2, spalte3],
        eingebettet,
        vorlage: vorlage.into(),
    }
}

/// Title in PDF: Mahnstage 1 means "Remembrance of payment", from stage 2 "Mahnung" (Mahnung).
fn titel(b: &Beleg) -> &'static str {
    match (b.art, b.mahnung.as_ref().map_or(1, |m| m.stufe)) {
        (Art::Mahnung, st) if st >= 2 => "Mahnung",
        (a, _) => a.titel(),
    }
}
