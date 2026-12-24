//! Evidence per article and country: the decision of CRADiPa (SD-04, migration 0025).
//!
//! CRADiPa owns the file. The shop keeps the reference (hash of the envelope), the time of the
//! check, the validity and the decision, bound to the revision of the article.
//!
//! * [`stand`]: what applies now. Checkout, approval, shipping and publication ask it every time.
//! * [`ablegen`]: stores a decision and books COMPLIANCE_GEPRUEFT.
//! * [`zu_pruefen`], [`uebernehmen`]: the daily check against CRADiPa (`ppc-core nachweise-pruefen`).
//! * [`lage_melden`]: open points for everything that blocks a sale or soon will.

use jiff::{SignedDuration, Timestamp};
use postgres::GenericClient;
use ppc_aufgabe::{self as aufgabe, Meldung, Prioritaet, Typ};
use ppc_cradipa::antworten::{Entscheidung, Produktstand};
use ppc_cradipa::journal::{Artikelbezug, ampel_text, artikel_geprueft};
use ppc_db::journal::{self, Antrag};
use serde_json::{Value, json};
use uuid::Uuid;

use crate::db::{Zeit, db};

/// The shop delivers only within Austria for now.
pub const LAND: &str = "AT";
/// CRADiPa gives no end date, so a decision counts for this long after the check.
pub const GUELTIG: SignedDuration = SignedDuration::from_hours(30 * 24);
/// So long before the end the evidence is renewed, or an open point appears.
pub const VORLAUF: SignedDuration = SignedDuration::from_hours(7 * 24);

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Lage {
    Gruen,
    /// Sale allowed, an admin has to look at it.
    Gelb,
    Fehlt,
    Rot,
    Abgelaufen,
    /// Manufacturer, part number or GTIN changed after the check: it was another product.
    Veraltet,
}

impl Lage {
    pub fn sperrt(self) -> bool {
        !matches!(self, Self::Gruen | Self::Gelb)
    }

    pub fn text(self) -> &'static str {
        match self {
            Self::Gruen => "Nachweis gültig",
            Self::Gelb => "Nachweis gültig, mit Hinweisen aus CRADiPa",
            Self::Fehlt => "Nachweis aus CRADiPa fehlt",
            Self::Rot => "von CRADiPa für dieses Land gesperrt",
            Self::Abgelaufen => "Nachweis abgelaufen",
            Self::Veraltet => "Nachweis gehört zu einem früheren Stand des Artikels",
        }
    }
}

/// The latest evidence of an article. `id` and `gueltig_bis` are missing only with [`Lage::Fehlt`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Stand {
    pub lage: Lage,
    pub id: Option<i64>,
    pub gueltig_bis: Option<Timestamp>,
    /// Envelope hash and rule version, to notice a change.
    basis: Option<(Vec<u8>, String, String)>,
}

/// The latest check always wins, so a new lock takes effect at once.
pub fn stand<C: GenericClient>(
    c: &mut C,
    nr: &str,
    land: &str,
    jetzt: Timestamp,
) -> Result<Stand, String> {
    let Some(r) = c
        .query_opt(
            "SELECT n.id, n.ampel, n.gueltig_bis, n.cce_sha256, n.regelstand,
                    r.daten->>'gtin' IS NOT DISTINCT FROM a.gtin
                    AND r.daten->>'hersteller' IS NOT DISTINCT FROM a.hersteller_id
                    AND r.daten->>'mpn' IS NOT DISTINCT FROM a.mpn
               FROM katalog.nachweis n
               JOIN katalog.artikel a ON a.artikelnummer = n.artikelnummer
               JOIN katalog.artikel_revision r
                 ON r.artikelnummer = n.artikelnummer AND r.revision = n.revision
              WHERE n.artikelnummer = $1 AND n.land = $2
              ORDER BY n.id DESC LIMIT 1",
            &[&nr, &land],
        )
        .map_err(db)?
    else {
        return Ok(Stand {
            lage: Lage::Fehlt,
            id: None,
            gueltig_bis: None,
            basis: None,
        });
    };
    let ampel: String = r.get(1);
    let bis: Timestamp = r.get(2);
    let lage = if ampel == "rot" {
        Lage::Rot
    } else if !r.get::<_, bool>(5) {
        Lage::Veraltet
    } else if bis <= jetzt {
        Lage::Abgelaufen
    } else if ampel == "gelb" {
        Lage::Gelb
    } else {
        Lage::Gruen
    };
    Ok(Stand {
        lage,
        id: Some(r.get(0)),
        gueltig_bis: Some(bis),
        basis: Some((r.get(3), r.get(4), ampel)),
    })
}

/// Stores a decision for the current revision of the article. `cce_hash` is the hash of the
/// envelope (hex) that CRADiPa decided on.
pub fn ablegen<C: GenericClient>(
    c: &mut C,
    nr: &str,
    land: &str,
    cce_hash: &str,
    e: &Entscheidung,
    gueltig_bis: Timestamp,
    z: &Zeit,
) -> Result<Uuid, String> {
    // The lock keeps the revision from changing until the end of the transaction.
    let gtin: Option<String> = c
        .query_opt(
            "SELECT gtin FROM katalog.artikel WHERE artikelnummer = $1 FOR UPDATE",
            &[&nr],
        )
        .map_err(db)?
        .ok_or_else(|| format!("Artikel {nr} unbekannt"))?
        .get(0);
    let gtin = gtin.ok_or_else(|| format!("Artikel {nr} hat keine GTIN"))?;
    let revision: i32 = c
        .query_one(
            "SELECT max(revision) FROM katalog.artikel_revision WHERE artikelnummer = $1",
            &[&nr],
        )
        .map_err(db)?
        .get(0);
    let b = artikel_geprueft(
        &gtin,
        cce_hash,
        land,
        e,
        &Artikelbezug {
            artikelnummer: nr,
            revision,
            geprueft: z.jetzt,
            gueltig_bis,
        },
    )?;
    let hash = b.doc_sha256.first().cloned().unwrap_or_default();
    let regeln: Vec<&str> = e.findings.iter().map(|f| f.rule_id.as_str()).collect();
    journal::buchen(
        c,
        &Antrag {
            event_id: b.event_id,
            typ: b.typ.into(),
            schema_version: b.schema_version,
            business_date: z.datum,
            actor: "ppc-core".into(),
            payload_kanon: b.payload_kanon,
            geschaefts_ref: b.geschaefts_ref,
            vorgang_id: None,
            refs_event_id: None,
            doc_sha256: b.doc_sha256,
        },
    )
    .map_err(db)?;
    // Same event = same check delivered twice.
    c.execute(
        "INSERT INTO katalog.nachweis (artikelnummer, revision, land, ampel, cce_sha256, regelstand,
             regeln, geprueft, gueltig_bis, event_id)
         VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, $10) ON CONFLICT (event_id) DO NOTHING",
        &[
            &nr,
            &revision,
            &land,
            &ampel_text(e.overall),
            &hash,
            &e.policy_pack_version,
            &regeln,
            &z.jetzt,
            &gueltig_bis,
            &b.event_id,
        ],
    )
    .map_err(db)?;
    Ok(b.event_id)
}

const IM_VERKAUF: &str =
    "SELECT artikelnummer, gtin FROM katalog.artikel WHERE status = 'aktiv' AND art = 'ware'";

/// Goods on sale with a GTIN: number and GTIN.
pub fn zu_pruefen<C: GenericClient>(c: &mut C) -> Result<Vec<(String, String)>, String> {
    Ok(c.query(
        &format!("{IM_VERKAUF} AND gtin IS NOT NULL ORDER BY artikelnummer"),
        &[],
    )
    .map_err(db)?
    .iter()
    .map(|r| (r.get(0), r.get(1)))
    .collect())
}

/// Takes over the answer of CRADiPa for an article. Stores it only if something changed or the
/// evidence ends soon, otherwise every day would book every article. Result: was it stored?
pub fn uebernehmen<C: GenericClient>(
    c: &mut C,
    nr: &str,
    land: &str,
    p: &Produktstand,
    z: &Zeit,
) -> Result<bool, String> {
    let r = c
        .query_opt(
            "SELECT gtin, mpn FROM katalog.artikel WHERE artikelnummer = $1",
            &[&nr],
        )
        .map_err(db)?
        .ok_or_else(|| format!("Artikel {nr} unbekannt"))?;
    let (gtin, mpn): (Option<String>, Option<String>) = (r.get(0), r.get(1));
    let i = &p.envelope.product_identity;
    if gtin.as_ref() != Some(&i.gtin) || (i.mpn.is_some() && i.mpn != mpn) {
        return Err(format!(
            "{nr}: Die Akte in CRADiPa gehört zu einem anderen Produkt"
        ));
    }
    let hash = p.envelope.hash_hex()?;
    let e = &p.policy_decision;
    let s = stand(c, nr, land, z.jetzt)?;
    let gleich = s.basis.as_ref().is_some_and(|(h, regelstand, ampel)| {
        hex::encode(h) == hash
            && *regelstand == e.policy_pack_version
            && ampel == ampel_text(e.overall)
    });
    let lange = s.gueltig_bis.is_some_and(|b| b > z.jetzt + VORLAUF);
    if gleich && lange && s.lage != Lage::Veraltet {
        return Ok(false);
    }
    ablegen(c, nr, land, &hash, e, z.jetzt + GUELTIG, z)?;
    Ok(true)
}

const BEZUG: &str = "NACHWEIS:";

/// Timetable (daily): one open point per article whose evidence blocks the sale, ends soon or is
/// yellow, and a single one for all articles without evidence. Points whose reason is gone are
/// closed. Result: number of articles on sale that cannot be ordered.
pub fn lage_melden<C: GenericClient>(c: &mut C, z: &Zeit) -> Result<usize, String> {
    let artikel: Vec<String> = c
        .query(&format!("{IM_VERKAUF} ORDER BY artikelnummer"), &[])
        .map_err(db)?
        .iter()
        .map(|r| r.get(0))
        .collect();
    let mut gesperrt = 0;
    let mut ohne = Vec::new();
    let mut aktuell = Vec::new();
    for nr in artikel {
        let s = stand(c, &nr, LAND, z.jetzt)?;
        gesperrt += usize::from(s.lage.sperrt());
        let endet = s.gueltig_bis.is_some_and(|b| b <= z.jetzt + VORLAUF);
        match s.lage {
            Lage::Fehlt => {
                ohne.push(nr);
                continue;
            }
            Lage::Gruen if !endet => continue,
            _ => {}
        }
        let offen: i64 = c
            .query_one(
                "SELECT count(*) FROM auftrag.bestellung b JOIN auftrag.position p ON p.bestellung = b.nummer
                  WHERE p.artikelnummer = $1 AND b.lieferland = $2
                    AND b.status IN ('wartet_firma', 'wartet_ppc', 'angenommen')",
                &[&nr, &LAND],
            )
            .map_err(db)?
            .get(0);
        let text = if s.lage.sperrt() {
            format!("nicht bestellbar, {}", s.lage.text())
        } else if endet {
            "Nachweis läuft in den nächsten 7 Tagen ab".into()
        } else {
            s.lage.text().into()
        };
        let m = Meldung {
            typ: Typ::Pflichten,
            bezug: format!("{BEZUG}{nr}:{LAND}"),
            satz: format!("{nr}: {text}. Offene Bestellungen damit: {offen}"),
            frist: if s.lage.sperrt() { None } else { s.gueltig_bis },
            prioritaet: if s.lage.sperrt() {
                Prioritaet::Dringend
            } else {
                Prioritaet::Normal
            },
            daten: json!({"artikelnummer": nr, "land": LAND, "nachweis": s.id, "lage": text,
                          "offene_bestellungen": offen}),
        };
        let gleich = json!({"nachweis": s.id, "lage": text});
        melden(c, &m, &gleich, z)?;
        aktuell.push(m.bezug);
    }
    if !ohne.is_empty() {
        let m = Meldung {
            typ: Typ::Pflichten,
            bezug: format!("{BEZUG}FEHLT:{LAND}"),
            satz: format!(
                "{} Artikel im Verkauf sind nicht bestellbar, der Nachweis aus CRADiPa fehlt",
                ohne.len()
            ),
            frist: None,
            prioritaet: Prioritaet::Dringend,
            daten: json!({"land": LAND, "artikel": ohne}),
        };
        melden(c, &m, &json!({"artikel": ohne}), z)?;
        aktuell.push(m.bezug);
    }
    for r in c
        .query(
            "SELECT bezug FROM aufgabe.punkt
              WHERE typ = $1 AND starts_with(bezug, $2) AND bezug <> ALL ($3)
                AND status IN ('offen', 'in_arbeit', 'zurueckgestellt')",
            &[&Typ::Pflichten.als_text(), &BEZUG, &aktuell],
        )
        .map_err(db)?
    {
        aufgabe::hinfaellig_falls_offen(
            c,
            Typ::Pflichten,
            r.get(0),
            "Nachweis in Ordnung oder Artikel nicht mehr im Verkauf",
            z.jetzt,
            z.datum,
        )?;
    }
    Ok(gesperrt)
}

fn melden<C: GenericClient>(
    c: &mut C,
    m: &Meldung,
    gleich: &Value,
    z: &Zeit,
) -> Result<(), String> {
    if !aufgabe::schon_entschieden(c, m.typ, &m.bezug, gleich)? {
        aufgabe::melden(c, m, z.jetzt, z.datum)?;
    }
    Ok(())
}
