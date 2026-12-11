//! `ppc-aufgabe`: die Seite „Offene Punkte“ von PPCShop (ShopPlan Kap. 48 §2).
//!
//! Grundregel: Kein Ablauf darf auf einen Admin warten, ohne dass ein offener
//! Punkt existiert. Es gibt **höchstens einen offenen Punkt je Typ und
//! Bezug**; tritt dieselbe Lage erneut auf, wird der bestehende Punkt
//! aktualisiert (Kap. 48 §2.2).
//!
//! * [`Typ`]: der Katalog der Typen aus Kap. 48 §2.4 als Aufzählung. Die
//!   Tabelle im Plan und die Hilfe der Admin-App werden daraus erzeugt
//!   ([`katalog_markdown`], `ppc-core aufgabentypen`).
//! * [`melden`], [`uebernehmen`], [`zurueckstellen`], [`abschliessen`],
//!   [`offene`]: die Abläufe mit der Datenbank (Migration 0008, Schema
//!   `aufgabe`), jeweils in der Transaktion des Aufrufers, mit den
//!   Journal-Ereignissen AUFGABE_ANGELEGT und AUFGABE_ABGESCHLOSSEN.
//!
//! Das Ticket im IT-Ticketsystem (Kap. 48 §2.3) entsteht über die Spalte
//! `ticket_status` als Warteschlange: `ausstehend` → der Ticket-Client legt
//! es an und trägt die IT-Ticket-ID ein ([`ticket_eintragen`]). Der Client
//! selbst kommt mit der Admin-API.

use jiff::civil::Date;
use jiff::{SignedDuration, Timestamp};
use postgres::GenericClient;
use ppc_db::journal::{self, Antrag};
use ppc_journal::kanon;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use uuid::Uuid;

/// Typen offener Punkte (Kap. 48 §2.4).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Typ {
    BestellungFreigabe,
    FirmenfreigabeUeberfaellig,
    BestellungOhneFortschritt,
    StornoAnfrage,
    Preisfreigabe,
    Mindestlager,
    LieferantAbgelehnt,
    KeinLieferant,
    LieferantAntwortetNicht,
    LieferungUeberfaellig,
    AusweichenVermeiden,
    Zahlung,
    Rueckabwicklung,
    Ware,
    Pflichten,
    Betrieb,
}

/// Priorität eines offenen Punkts.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Prioritaet {
    Normal,
    /// Frist in weniger als 1 Werktag oder Kunde wartet.
    Dringend,
    /// Gesetzliche Frist, Sicherheit.
    Kritisch,
}

impl Prioritaet {
    pub fn als_text(self) -> &'static str {
        match self {
            Self::Normal => "normal",
            Self::Dringend => "dringend",
            Self::Kritisch => "kritisch",
        }
    }

    fn aus_text(t: &str) -> Prioritaet {
        match t {
            "dringend" => Self::Dringend,
            "kritisch" => Self::Kritisch,
            _ => Self::Normal,
        }
    }
}

/// Beschreibung eines Typs, wie sie die Admin-App und der Plan zeigen.
#[derive(Debug, Clone, Copy)]
pub struct Beschreibung {
    pub name: &'static str,
    pub ausloeser: &'static str,
    pub entscheidungen: &'static [&'static str],
    pub frist: &'static str,
    /// Admin-Stufe der Entscheidung (Kap. 41 §4).
    pub admin_stufe: i16,
}

impl Typ {
    pub const ALLE: [Typ; 16] = [
        Typ::BestellungFreigabe,
        Typ::FirmenfreigabeUeberfaellig,
        Typ::BestellungOhneFortschritt,
        Typ::StornoAnfrage,
        Typ::Preisfreigabe,
        Typ::Mindestlager,
        Typ::LieferantAbgelehnt,
        Typ::KeinLieferant,
        Typ::LieferantAntwortetNicht,
        Typ::LieferungUeberfaellig,
        Typ::AusweichenVermeiden,
        Typ::Zahlung,
        Typ::Rueckabwicklung,
        Typ::Ware,
        Typ::Pflichten,
        Typ::Betrieb,
    ];

    /// Kurzname in der Datenbank (`aufgabe.punkt.typ`).
    pub fn als_text(self) -> &'static str {
        match self {
            Self::BestellungFreigabe => "bestellung_freigabe",
            Self::FirmenfreigabeUeberfaellig => "firmenfreigabe_ueberfaellig",
            Self::BestellungOhneFortschritt => "bestellung_ohne_fortschritt",
            Self::StornoAnfrage => "storno_anfrage",
            Self::Preisfreigabe => "preisfreigabe",
            Self::Mindestlager => "mindestlager",
            Self::LieferantAbgelehnt => "lieferant_abgelehnt",
            Self::KeinLieferant => "kein_lieferant",
            Self::LieferantAntwortetNicht => "lieferant_antwortet_nicht",
            Self::LieferungUeberfaellig => "lieferung_ueberfaellig",
            Self::AusweichenVermeiden => "ausweichen_vermeiden",
            Self::Zahlung => "zahlung",
            Self::Rueckabwicklung => "rueckabwicklung",
            Self::Ware => "ware",
            Self::Pflichten => "pflichten",
            Self::Betrieb => "betrieb",
        }
    }

    pub fn aus_text(t: &str) -> Option<Typ> {
        Typ::ALLE.into_iter().find(|x| x.als_text() == t)
    }

    pub fn beschreibung(self) -> Beschreibung {
        let b = |name, ausloeser, entscheidungen, frist, admin_stufe| Beschreibung {
            name,
            ausloeser,
            entscheidungen,
            frist,
            admin_stufe,
        };
        match self {
            Self::BestellungFreigabe => b(
                "Bestellung wartet auf PPC-Freigabe",
                "A-08",
                &["freigeben", "ablehnen", "angebot_statt_bestellung"],
                "2 Werktage, dringend nach 1; danach erlischt die Bestellung (O-91)",
                2,
            ),
            Self::FirmenfreigabeUeberfaellig => b(
                "Firmenfreigabe überfällig (nur Hinweis)",
                "A-07, 10 Tage ohne Entscheidung beim Kunden",
                &["kunden_erinnern", "nichts_tun"],
                "Bestellung erlischt nach 14 Tagen",
                2,
            ),
            Self::BestellungOhneFortschritt => b(
                "Offene Bestellung ohne Fortschritt",
                "Auftrag angenommen, nach 2 Werktagen weder bestellt noch kommissioniert",
                &["ursache_klaeren", "lieferant_waehlen"],
                "täglich neu bewertet",
                2,
            ),
            Self::StornoAnfrage => b(
                "Storno-Anfrage",
                "A-06 „AB nach Annahme“ bei bestellter Ware",
                &["storno_beim_lieferanten", "lagerware", "ablehnen"],
                "1 Werktag",
                3,
            ),
            Self::Preisfreigabe => b(
                "Preisfreigabe",
                "A-26",
                &["freigeben", "verwerfen"],
                "24 h; danach vorübergehend nicht bestellbar, wenn der Mindestaufschlag unterschritten ist (O-94)",
                3,
            ),
            Self::Mindestlager => b(
                "Mindestlager unterschritten",
                "Kap. 48 §3",
                &["nachbestellen", "mindestlager_aendern", "zurueckstellen"],
                "sofort sichtbar; dringend, wenn der freie Bestand 0 ist",
                2,
            ),
            Self::LieferantAbgelehnt => b(
                "Lieferant hat abgelehnt",
                "Kap. 48 §5.1",
                &[
                    "ersatz_bestaetigen",
                    "anderen_lieferanten_waehlen",
                    "ersatz_stornieren",
                    "lieferant_sperren",
                ],
                "1 Werktag; Ersatzbestellung läuft schon",
                2,
            ),
            Self::KeinLieferant => b(
                "Kein Lieferant mehr",
                "Kap. 48 §5.4",
                &[
                    "woanders_bestellen",
                    "alternative_vorschlagen",
                    "kunden_fragen",
                    "stornieren",
                    "warten",
                ],
                "1 Werktag, dann kritisch; keine automatische Stornierung",
                2,
            ),
            Self::LieferantAntwortetNicht => b(
                "Lieferant antwortet nicht",
                "A-13, 24 Stunden ohne Bestätigung",
                &["abgleich_bestaetigen", "als_abgelehnt_werten", "nachfragen"],
                "dringend",
                2,
            ),
            Self::LieferungUeberfaellig => b(
                "Lieferung überfällig",
                "A-14",
                &["nachfragen", "kunden_informieren"],
                "täglich",
                2,
            ),
            Self::AusweichenVermeiden => b(
                "Ausweichen auf „vermeiden“",
                "Kap. 48 §4: nur noch ein Lieferant der Kategorie „vermeiden“",
                &["zur_kenntnis"],
                "Hinweis; bestellt wird trotzdem automatisch",
                1,
            ),
            Self::Zahlung => b(
                "Zahlungen",
                "A-09 bis A-12",
                &["zuordnen", "erstatten"],
                "je Ablauf",
                3,
            ),
            Self::Rueckabwicklung => b(
                "Rückabwicklung",
                "A-18 bis A-20, A-31",
                &["je_ablauf"],
                "gesetzliche Fristen",
                3,
            ),
            Self::Ware => b("Ware", "A-14, A-36", &["je_ablauf"], "–", 2),
            Self::Pflichten => b(
                "Pflichten",
                "Kap. 44, 46",
                &["je_ablauf"],
                "gesetzlich, z. B. 24 h (kritisch)",
                3,
            ),
            Self::Betrieb => b(
                "Betrieb",
                "Feed-Fehler, Siegel, Integritätswarnung, Schreibstopp, Release",
                &["je_ablauf"],
                "–",
                2,
            ),
        }
    }
}

/// Der Typen-Katalog als Markdown-Tabelle (für Plan und Hilfe).
pub fn katalog_markdown() -> String {
    let mut s = String::from(
        "| Typ | Kurzname | Auslöser | Mögliche Entscheidungen | Frist und Automatik | Admin-Stufe |\n|---|---|---|---|---|---|\n",
    );
    for t in Typ::ALLE {
        let b = t.beschreibung();
        s.push_str(&format!(
            "| {} | `{}` | {} | {} | {} | {} |\n",
            b.name,
            t.als_text(),
            b.ausloeser,
            b.entscheidungen.join(", "),
            b.frist,
            b.admin_stufe
        ));
    }
    s
}

/// Ein neuer oder aktualisierter offener Punkt.
#[derive(Debug, Clone)]
pub struct Meldung {
    pub typ: Typ,
    /// Bezug, z. B. `ARTIKEL:A-000001` oder `ARTIKEL:A-000001/LAGER:pilgersdorf`.
    pub bezug: String,
    /// Worum es geht, ein Satz.
    pub satz: String,
    pub frist: Option<Timestamp>,
    pub prioritaet: Prioritaet,
    /// Daten für die Entscheidung (z. B. vorgeschlagene Menge und Lieferant).
    pub daten: Value,
}

/// Was [`melden`] getan hat.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Gemeldet {
    Neu(String),
    Aktualisiert(String),
    /// Punkt ist bis zu einem Datum zurückgestellt und bleibt es.
    Zurueckgestellt(String),
}

impl Gemeldet {
    pub fn nummer(&self) -> &str {
        match self {
            Self::Neu(n) | Self::Aktualisiert(n) | Self::Zurueckgestellt(n) => n,
        }
    }
}

/// Ein offener Punkt aus der Datenbank.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Punkt {
    pub nummer: String,
    pub typ: Typ,
    pub bezug: String,
    pub satz: String,
    pub frist: Option<Timestamp>,
    pub prioritaet: Prioritaet,
    pub admin_stufe: i16,
    pub status: String,
    pub bearbeiter: Option<String>,
    pub zurueck_bis: Option<Date>,
    pub it_ticket_id: Option<String>,
    pub daten: Value,
}

fn db(e: postgres::Error) -> String {
    e.as_db_error()
        .map(|d| d.message().to_string())
        .unwrap_or_else(|| e.to_string())
}

fn buchen<C: GenericClient>(
    c: &mut C,
    typ: &str,
    bezug: &str,
    inhalt: &Value,
    actor: &str,
    datum: Date,
    refs: Option<Uuid>,
) -> Result<Uuid, String> {
    let a = Antrag {
        event_id: Uuid::new_v4(),
        typ: typ.into(),
        schema_version: 1,
        business_date: datum,
        actor: actor.into(),
        payload_kanon: kanon::kanonisch(inhalt).map_err(|e| e.to_string())?,
        geschaefts_ref: bezug.into(),
        vorgang_id: None,
        refs_event_id: refs,
        doc_sha256: Vec::new(),
    };
    journal::buchen(c, &a).map_err(db)?;
    Ok(a.event_id)
}

const OFFEN: &str = "status IN ('offen', 'in_arbeit', 'zurueckgestellt')";

fn zeile(r: &postgres::Row) -> Punkt {
    let typ: String = r.get(1);
    Punkt {
        nummer: r.get(0),
        typ: Typ::aus_text(&typ).unwrap_or(Typ::Betrieb),
        bezug: r.get(2),
        satz: r.get(3),
        frist: r.get(4),
        prioritaet: Prioritaet::aus_text(r.get(5)),
        admin_stufe: r.get(6),
        status: r.get(7),
        bearbeiter: r.get(8),
        zurueck_bis: r.get(9),
        it_ticket_id: r.get(10),
        daten: r.get(11),
    }
}

const SPALTEN: &str =
    "nummer, typ, bezug, satz, frist, prioritaet, admin_stufe, status, bearbeiter,
                       zurueck_bis, it_ticket_id, daten";

/// Der offene (auch in Arbeit oder zurückgestellte) Punkt zu Typ und Bezug.
pub fn offener<C: GenericClient>(
    c: &mut C,
    typ: Typ,
    bezug: &str,
) -> Result<Option<Punkt>, String> {
    Ok(c.query_opt(
        &format!("SELECT {SPALTEN} FROM aufgabe.punkt WHERE typ = $1 AND bezug = $2 AND {OFFEN}"),
        &[&typ.als_text(), &bezug],
    )
    .map_err(db)?
    .map(|r| zeile(&r)))
}

/// Legt einen offenen Punkt an oder aktualisiert den bestehenden (Kap. 48
/// §2.2). Ein zurückgestellter Punkt bleibt bis zu seinem Datum
/// zurückgestellt; danach öffnet ihn die nächste Meldung wieder.
pub fn melden<C: GenericClient>(
    c: &mut C,
    m: &Meldung,
    jetzt: Timestamp,
    datum: Date,
) -> Result<Gemeldet, String> {
    // Gleichzeitige Meldungen derselben Lage dürfen keinen zweiten Punkt anlegen.
    c.execute(
        "SELECT pg_advisory_xact_lock(hashtextextended('aufgabe:' || $1 || ':' || $2, 0))",
        &[&m.typ.als_text(), &m.bezug],
    )
    .map_err(db)?;
    if let Some(p) = offener(c, m.typ, &m.bezug)? {
        if p.status == "zurueckgestellt" && p.zurueck_bis.is_some_and(|d| d > datum) {
            return Ok(Gemeldet::Zurueckgestellt(p.nummer));
        }
        let status = if p.status == "zurueckgestellt" {
            "offen"
        } else {
            p.status.as_str()
        };
        c.execute(
            "UPDATE aufgabe.punkt SET satz = $2, frist = $3, prioritaet = $4, daten = $5,
                    status = $6, zurueck_bis = CASE WHEN $6 = 'offen' AND status = 'zurueckgestellt'
                                                    THEN NULL ELSE zurueck_bis END,
                    geaendert = $7
              WHERE nummer = $1",
            &[
                &p.nummer,
                &m.satz,
                &m.frist,
                &m.prioritaet.als_text(),
                &m.daten,
                &status,
                &jetzt,
            ],
        )
        .map_err(db)?;
        return Ok(Gemeldet::Aktualisiert(p.nummer));
    }
    let jahr = i32::from(datum.year());
    let lfd: i32 = c
        .query_one(
            "INSERT INTO aufgabe.zaehler (jahr, letzte) VALUES ($1, 1)
             ON CONFLICT (jahr) DO UPDATE SET letzte = aufgabe.zaehler.letzte + 1
             RETURNING letzte",
            &[&jahr],
        )
        .map_err(db)?
        .get(0);
    let nummer = format!("OP-{jahr:04}-{lfd:06}");
    let b = m.typ.beschreibung();
    let ev = buchen(
        c,
        "AUFGABE_ANGELEGT",
        &m.bezug,
        &json!({
            "nummer": nummer,
            "typ": m.typ.als_text(),
            "bezug": m.bezug,
            "satz": m.satz,
            "prioritaet": m.prioritaet.als_text(),
            "admin_stufe": b.admin_stufe,
            "frist": m.frist.map(|f| f.to_string()),
        }),
        "ppc-core",
        datum,
        None,
    )?;
    c.execute(
        "INSERT INTO aufgabe.punkt (nummer, typ, bezug, satz, frist, prioritaet, admin_stufe,
             daten, angelegt, geaendert, event_id)
         VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, $9, $10)",
        &[
            &nummer,
            &m.typ.als_text(),
            &m.bezug,
            &m.satz,
            &m.frist,
            &m.prioritaet.als_text(),
            &b.admin_stufe,
            &m.daten,
            &jetzt,
            &ev,
        ],
    )
    .map_err(db)?;
    Ok(Gemeldet::Neu(nummer))
}

fn sperren<C: GenericClient>(c: &mut C, nummer: &str) -> Result<Punkt, String> {
    let r = c
        .query_opt(
            &format!("SELECT {SPALTEN} FROM aufgabe.punkt WHERE nummer = $1 FOR UPDATE"),
            &[&nummer],
        )
        .map_err(db)?
        .ok_or_else(|| format!("offener Punkt {nummer} unbekannt"))?;
    let p = zeile(&r);
    if !matches!(p.status.as_str(), "offen" | "in_arbeit" | "zurueckgestellt") {
        return Err(format!("Punkt {nummer} ist {}", p.status));
    }
    Ok(p)
}

/// Ein Admin übernimmt einen Punkt („in Arbeit“) oder gibt ihn mit `None`
/// zurück (Kap. 48 §2.5 AB).
pub fn uebernehmen<C: GenericClient>(
    c: &mut C,
    nummer: &str,
    admin: Option<&str>,
    jetzt: Timestamp,
) -> Result<(), String> {
    sperren(c, nummer)?;
    let status = if admin.is_some() {
        "in_arbeit"
    } else {
        "offen"
    };
    c.execute(
        "UPDATE aufgabe.punkt SET status = $2, bearbeiter = $3, geaendert = $4 WHERE nummer = $1",
        &[&nummer, &status, &admin, &jetzt],
    )
    .map_err(db)?;
    Ok(())
}

/// Stellt einen Punkt bis zu einem Datum zurück („ignorieren bis Datum“).
pub fn zurueckstellen<C: GenericClient>(
    c: &mut C,
    nummer: &str,
    bis: Date,
    admin: &str,
    jetzt: Timestamp,
) -> Result<(), String> {
    sperren(c, nummer)?;
    c.execute(
        "UPDATE aufgabe.punkt SET status = 'zurueckgestellt', zurueck_bis = $2, bearbeiter = $3,
                geaendert = $4
          WHERE nummer = $1",
        &[&nummer, &bis, &admin, &jetzt],
    )
    .map_err(db)?;
    Ok(())
}

/// Wie ein Punkt endet.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Abschluss {
    /// Entscheidung eines Admins (mit Bezug auf seine ADMIN_AKTION).
    Erledigt {
        entscheidung: String,
        admin: String,
        admin_event: Option<Uuid>,
    },
    /// Die Lage ist von selbst weggefallen (z. B. Bestand wieder ausreichend).
    Hinfaellig { grund: String },
}

/// Schließt den Punkt ab und bucht AUFGABE_ABGESCHLOSSEN mit Dauer und
/// IT-Ticket-ID. Das Ticket wird danach vom Ticket-Client geschlossen
/// (`ticket_status` = `schliessen`).
pub fn abschliessen<C: GenericClient>(
    c: &mut C,
    nummer: &str,
    a: &Abschluss,
    jetzt: Timestamp,
    datum: Date,
) -> Result<Uuid, String> {
    let p = sperren(c, nummer)?;
    let angelegt: Timestamp = c
        .query_one(
            "SELECT angelegt FROM aufgabe.punkt WHERE nummer = $1",
            &[&nummer],
        )
        .map_err(db)?
        .get(0);
    let dauer = jetzt.duration_since(angelegt).max(SignedDuration::ZERO);
    let (status, entscheidung, wer, grund, refs) = match a {
        Abschluss::Erledigt {
            entscheidung,
            admin,
            admin_event,
        } => (
            "erledigt",
            entscheidung.as_str(),
            admin.as_str(),
            "",
            *admin_event,
        ),
        Abschluss::Hinfaellig { grund } => ("hinfaellig", "", "ppc-core", grund.as_str(), None),
    };
    let ev = buchen(
        c,
        "AUFGABE_ABGESCHLOSSEN",
        &p.bezug,
        &json!({
            "nummer": nummer,
            "typ": p.typ.als_text(),
            "bezug": p.bezug,
            "status": status,
            "entscheidung": entscheidung,
            "grund": grund,
            "dauer_s": dauer.as_secs().to_string(),
            "ticket_id": p.it_ticket_id,
        }),
        wer,
        datum,
        refs,
    )?;
    c.execute(
        "UPDATE aufgabe.punkt SET status = $2, entscheidung = $3, grund = $4, bearbeiter = $5,
                abgeschlossen = $6, geaendert = $6,
                ticket_status = CASE WHEN ticket_status = 'angelegt' THEN 'schliessen'
                                     WHEN ticket_status = 'ausstehend' THEN 'entfaellt'
                                     ELSE ticket_status END
          WHERE nummer = $1",
        &[&nummer, &status, &entscheidung, &grund, &wer, &jetzt],
    )
    .map_err(db)?;
    Ok(ev)
}

/// Schließt den offenen Punkt zu Typ und Bezug als hinfällig, falls es einen gibt.
pub fn hinfaellig_falls_offen<C: GenericClient>(
    c: &mut C,
    typ: Typ,
    bezug: &str,
    grund: &str,
    jetzt: Timestamp,
    datum: Date,
) -> Result<Option<String>, String> {
    let Some(p) = offener(c, typ, bezug)? else {
        return Ok(None);
    };
    abschliessen(
        c,
        &p.nummer,
        &Abschluss::Hinfaellig {
            grund: grund.into(),
        },
        jetzt,
        datum,
    )?;
    Ok(Some(p.nummer))
}

/// Trägt die IT-Ticket-ID ein, die das Ticketsystem geliefert hat.
pub fn ticket_eintragen<C: GenericClient>(
    c: &mut C,
    nummer: &str,
    it_ticket_id: &str,
) -> Result<(), String> {
    let n = c
        .execute(
            "UPDATE aufgabe.punkt SET it_ticket_id = $2, ticket_status = 'angelegt'
              WHERE nummer = $1 AND ticket_status = 'ausstehend'",
            &[&nummer, &it_ticket_id],
        )
        .map_err(db)?;
    if n != 1 {
        return Err(format!("Punkt {nummer} wartet auf kein Ticket"));
    }
    Ok(())
}

/// Alle offenen Punkte, dringende zuerst, dann nach Frist.
pub fn offene<C: GenericClient>(c: &mut C) -> Result<Vec<Punkt>, String> {
    Ok(c.query(
        &format!(
            "SELECT {SPALTEN} FROM aufgabe.punkt WHERE {OFFEN}
                  ORDER BY CASE prioritaet WHEN 'kritisch' THEN 0 WHEN 'dringend' THEN 1 ELSE 2 END,
                           frist NULLS LAST, nummer"
        ),
        &[],
    )
    .map_err(db)?
    .iter()
    .map(zeile)
    .collect())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn katalog_vollstaendig_und_eindeutig() {
        let mut namen: Vec<&str> = Typ::ALLE.iter().map(|t| t.als_text()).collect();
        namen.sort_unstable();
        namen.dedup();
        assert_eq!(namen.len(), Typ::ALLE.len());
        for t in Typ::ALLE {
            assert_eq!(Typ::aus_text(t.als_text()), Some(t));
            let b = t.beschreibung();
            assert!(!b.entscheidungen.is_empty());
            assert!((1..=4).contains(&b.admin_stufe));
        }
        assert_eq!(Typ::Preisfreigabe.beschreibung().admin_stufe, 3);
        let md = katalog_markdown();
        assert_eq!(md.lines().count(), 2 + Typ::ALLE.len());
        assert!(md.contains("Mindestlager unterschritten"));
    }
}
