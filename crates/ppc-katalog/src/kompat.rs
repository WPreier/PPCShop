// Co-author: OpenAI Codex
//! Characteristics and compatibility with the database (migration 0008; rules in `ppc-kompat`).
//!
//! * [`merkmale_setzen`]: category and characteristics of an article, checked
//!   gegen die Merkmalsvorlage (SV-11), Ereignis ARTIKEL_GEAENDERT,
//! * [`art_setzen`]: Goods, services, subscription or parcel (goods only have
//!   The rules of the warehouse, Chapter 48 §3.1),
//! * [`pruefen`]: Shopping Cart, Package Editor and MCP `kompatibilitaet_pruefen`
//!   (KOM-01),
//! * [`passende`]: Product page "suitable products" and accessory proposal
//!   (KOM-02): nur Artikel mit sicherem „passt“.

use postgres::GenericClient;
use ppc_kompat::{self as kompat, Bericht, Kategorie, Merkmale, Teil};
use serde_json::json;
use uuid::Uuid;

use crate::db::{Zeit, artikel_ref, buchen, db};

/// Sets category and features. The characteristics must match the template.
pub fn merkmale_setzen<C: GenericClient>(
    c: &mut C,
    nr: &str,
    kategorie: Kategorie,
    merkmale: &Merkmale,
    actor: &str,
    z: &Zeit,
) -> Result<Uuid, String> {
    kompat::merkmale_pruefen(kategorie, merkmale).map_err(|f| f.join("; "))?;
    let wert = serde_json::to_value(merkmale).map_err(|e| e.to_string())?;
    let n = c
        .execute(
            "UPDATE katalog.artikel SET kategorie = $2, merkmale = $3, geaendert = $4
              WHERE artikelnummer = $1",
            &[&nr, &kategorie.als_text(), &wert, &z.jetzt],
        )
        .map_err(db)?;
    if n != 1 {
        return Err(format!("Artikel {nr} unbekannt"));
    }
    buchen(
        c,
        "ARTIKEL_GEAENDERT",
        &artikel_ref(nr),
        &json!({"artikelnummer": nr, "kategorie": kategorie.als_text(), "merkmale": wert}),
        actor,
        z.datum,
        Vec::new(),
        None,
    )
}

/// Type of article: `ware`, `dienstleistung`, `abo` or `paket`.
pub fn art_setzen<C: GenericClient>(
    c: &mut C,
    nr: &str,
    art: &str,
    actor: &str,
    z: &Zeit,
) -> Result<Uuid, String> {
    if !matches!(art, "ware" | "dienstleistung" | "abo" | "paket") {
        return Err(format!("Art {art} unbekannt"));
    }
    let n = c
        .execute(
            "UPDATE katalog.artikel SET art = $2, geaendert = $3 WHERE artikelnummer = $1",
            &[&nr, &art, &z.jetzt],
        )
        .map_err(db)?;
    if n != 1 {
        return Err(format!("Artikel {nr} unbekannt"));
    }
    buchen(
        c,
        "ARTIKEL_GEAENDERT",
        &artikel_ref(nr),
        &json!({"artikelnummer": nr, "art": art}),
        actor,
        z.datum,
        Vec::new(),
        None,
    )
}

fn teil(
    nr: String,
    kategorie: Option<String>,
    merkmale: serde_json::Value,
    menge: u32,
) -> Option<Teil> {
    let kategorie = Kategorie::aus_text(&kategorie?)?;
    // A record that does not (no longer) match the template counts with the readable features;
    // missing results "unknown" .
    let merkmale: Merkmale = serde_json::from_value(merkmale).unwrap_or_default();
    Some(Teil {
        artikelnummer: nr,
        kategorie,
        merkmale,
        menge,
    })
}

/// Checks items with quantity (shopping basket, package). Articles without category do not
/// participate; unknown items are an error.
pub fn pruefen<C: GenericClient>(c: &mut C, positionen: &[(&str, u32)]) -> Result<Bericht, String> {
    let mut teile = Vec::with_capacity(positionen.len());
    for (nr, menge) in positionen {
        let r = c
            .query_opt(
                "SELECT kategorie, merkmale FROM katalog.artikel WHERE artikelnummer = $1",
                &[nr],
            )
            .map_err(db)?
            .ok_or_else(|| format!("Artikel {nr} unbekannt"))?;
        if let Some(t) = teil((*nr).to_string(), r.get(0), r.get(1), *menge) {
            teile.push(t);
        }
    }
    Ok(kompat::pruefen(&teile))
}

/// Aktive Artikel der Kategorie `in_kategorie`, die sicher zu `nr` passen (KOM-02).
pub fn passende<C: GenericClient>(
    c: &mut C,
    nr: &str,
    in_kategorie: Kategorie,
) -> Result<Vec<String>, String> {
    let r = c
        .query_opt(
            "SELECT kategorie, merkmale FROM katalog.artikel WHERE artikelnummer = $1",
            &[&nr],
        )
        .map_err(db)?
        .ok_or_else(|| format!("Artikel {nr} unbekannt"))?;
    let Some(basis) = teil(nr.to_string(), r.get(0), r.get(1), 1) else {
        return Ok(Vec::new());
    };
    let kandidaten = c
        .query(
            "SELECT artikelnummer, kategorie, merkmale FROM katalog.artikel
              WHERE status = 'aktiv' AND kategorie = $1 AND artikelnummer <> $2
              ORDER BY artikelnummer",
            &[&in_kategorie.als_text(), &nr],
        )
        .map_err(db)?;
    Ok(kandidaten
        .iter()
        .filter_map(|r| teil(r.get(0), r.get(1), r.get(2), 1))
        .filter(|t| kompat::passt_sicher(&basis, t))
        .map(|t| t.artikelnummer)
        .collect())
}
