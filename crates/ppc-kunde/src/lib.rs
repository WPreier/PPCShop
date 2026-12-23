//! `ppc-kunde`: customers of PPCShop (ShopPlan chapters 20, 35 SV-05, 39, 53; migration 0023).
//!
//! * Account of a company or a private person, with the customer number from the number register
//!   (0017). This number is the only thing the journal knows about a customer (`customer_ref`).
//! * Users of a company with role, approval right and monthly budget.
//! * Terms (invoice purchase, order limit, immediate acceptance, discounts): admin level 3.
//! * Lock and unlock.
//! * Deletion request (chapter 39 rule 3): class B is deleted, class A is locked.
//!
//! Every function runs in the transaction of the caller and books its event there (O-79).
//! Role: `ppc_core`. No event contains a name, address or mail address (chapter 39 rule 2).

pub mod vorgabe;

use jiff::civil::Date;
use postgres::{GenericClient, Row};
use ppc_db::journal::{self, Antrag};
use ppc_db::protokoll::{self, AdminAktion};
use ppc_journal::kanon;
use ppc_katalog::db::{Admin, Zeit};
use ppc_preis::{Bp, Cent};
use serde_json::{Value, json};
use uuid::Uuid;

/// Years a customer's documents are kept after the end of the calendar year (§ 132 BAO).
const FRIST_JAHRE: i16 = 7;
/// Distance sales to other EU countries (OSS, Art. 63c VAT Implementing Regulation).
const FRIST_JAHRE_OSS: i16 = 10;

pub fn db(e: postgres::Error) -> String {
    e.as_db_error()
        .map(|d| d.message().to_string())
        .unwrap_or_else(|| e.to_string())
}

/// Reference of a customer in the journal and in open points.
pub fn bezug(kundennummer: &str) -> String {
    format!("KUNDE:{kundennummer}")
}

/// Books an event in the transaction of the caller and returns its id.
pub fn buchen<C: GenericClient>(
    c: &mut C,
    typ: &str,
    bezug: &str,
    inhalt: &Value,
    actor: &str,
    z: &Zeit,
    refs: Option<Uuid>,
) -> Result<Uuid, String> {
    let a = Antrag {
        event_id: Uuid::new_v4(),
        typ: typ.into(),
        schema_version: 1,
        business_date: z.datum,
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

/// ADMIN_AKTION with the given level; returns its event id.
#[allow(clippy::too_many_arguments)]
pub fn admin_aktion<C: GenericClient>(
    c: &mut C,
    a: &Admin,
    stufe: i16,
    aktion: &str,
    grund: &str,
    bezug: &str,
    details: Value,
    z: &Zeit,
) -> Result<Uuid, String> {
    let g = protokoll::admin_aktion_buchen(
        c,
        &AdminAktion {
            admin: a.name.clone(),
            stufe,
            aktion: aktion.into(),
            grund: grund.into(),
            bestaetigung: a.bestaetigung,
            it_ticket_id: a.it_ticket_id.clone(),
            business_date: z.datum,
            geschaefts_ref: bezug.into(),
            details,
        },
    )?;
    c.query_one(
        "SELECT event_id FROM journal.ereignis WHERE seq = $1",
        &[&g.seq],
    )
    .map(|r| r.get(0))
    .map_err(db)
}

// ------------------------------------------------------------ Types

macro_rules! auswahl {
    ($(#[$m:meta])* $name:ident { $($v:ident = $t:literal),+ $(,)? }) => {
        $(#[$m])*
        #[derive(Debug, Clone, Copy, PartialEq, Eq)]
        pub enum $name { $($v),+ }
        impl $name {
            pub fn als_text(self) -> &'static str {
                match self { $(Self::$v => $t),+ }
            }
            pub fn aus_text(t: &str) -> Option<Self> {
                match t { $($t => Some(Self::$v),)+ _ => None }
            }
        }
    };
}

auswahl!(
    /// Company or private person. Decides which rules apply, not who may order.
    Kundenart { Firma = "firma", Privat = "privat" }
);
auswahl!(
    /// Role in a company account (chapter 20).
    Rolle {
        Inhaber = "inhaber",
        Admin = "admin",
        Besteller = "besteller",
        Buchhaltung = "buchhaltung",
        Leser = "leser",
    }
);
auswahl!(
    /// How the account was confirmed (SV-01).
    Weg { Admin = "ADMIN", Whatsapp = "WHATSAPP", KiAnruf = "KI_ANRUF", Uid = "UID" }
);
auswahl!(
    /// Why a customer may not order. Fixed values, because free text could name a person.
    Sperrgrund {
        Zahlungsverzug = "zahlungsverzug",
        Pruefung = "pruefung",
        Missbrauch = "missbrauch",
        Kundenwunsch = "kundenwunsch",
    }
);
auswahl!(
    /// Purpose of an address.
    Adressart { Rechnung = "rechnung", Lieferung = "lieferung" }
);

impl Rolle {
    /// K-01: readers and accounting do not order.
    pub fn darf_bestellen(self) -> bool {
        matches!(self, Self::Inhaber | Self::Admin | Self::Besteller)
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Adresse {
    pub art: Adressart,
    pub name: String,
    pub zusatz: String,
    pub strasse: String,
    pub plz: String,
    pub ort: String,
    /// ISO 3166-1 alpha-2.
    pub land: String,
}

impl Adresse {
    /// The address as it is fixed in an order.
    pub fn als_json(&self) -> Value {
        json!({"name": self.name, "zusatz": self.zusatz, "strasse": self.strasse,
               "plz": self.plz, "ort": self.ort, "land": self.land})
    }
}

/// Data for a new account with its first user (the owner) and billing address.
#[derive(Debug, Clone)]
pub struct NeuerKunde {
    pub art: Kundenart,
    pub direktkunde: bool,
    pub name: String,
    pub uid: Option<String>,
    pub inhaber_name: String,
    pub inhaber_email: String,
    pub rechnungsadresse: Adresse,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Angelegt {
    pub kundennummer: String,
    pub inhaber: Uuid,
    pub rechnungsadresse: Uuid,
}

/// Terms of a customer (admin level 3, KUNDENREGEL_GEAENDERT).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Regel {
    /// Purchase on invoice approved by PPC (K-17).
    pub rechnungskauf: bool,
    /// O-92: no PPC approval, the order is accepted at once. Requires invoice purchase.
    pub sofortannahme: bool,
    /// Cumulative over open orders, open claims and the new order (K-19).
    pub bestellgrenze: Cent,
    pub zahlungsziel_tage: i32,
    pub skonto: Bp,
    pub skonto_tage: i32,
}

impl Default for Regel {
    /// Defaults of migration 0023: no invoice purchase, order limit € 1,000.
    fn default() -> Self {
        Self {
            rechnungskauf: false,
            sofortannahme: false,
            bestellgrenze: Cent(100_000),
            zahlungsziel_tage: 14,
            skonto: Bp(0),
            skonto_tage: 0,
        }
    }
}

impl Regel {
    fn als_json(&self) -> Value {
        json!({
            "rechnungskauf": self.rechnungskauf,
            "sofortannahme": self.sofortannahme,
            "bestellgrenze_cent": self.bestellgrenze.0.to_string(),
            "zahlungsziel_tage": self.zahlungsziel_tage,
            "skonto_bp": self.skonto.0,
            "skonto_tage": self.skonto_tage,
        })
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Konto {
    pub kundennummer: String,
    pub art: Kundenart,
    pub direktkunde: bool,
    pub name: String,
    pub uid: Option<String>,
    pub bestaetigt: bool,
    pub regel: Regel,
    /// Joint monthly budget of the company (SV-05).
    pub budget_monat: Option<Cent>,
    pub gesperrt: Option<Sperrgrund>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Benutzer {
    pub id: Uuid,
    pub kundennummer: String,
    pub name: String,
    pub rolle: Rolle,
    pub freigaberecht: bool,
    pub budget_monat: Option<Cent>,
    pub aktiv: bool,
}

impl Benutzer {
    /// SV-05: decision makers and customer admins approve on equal terms.
    pub fn darf_freigeben(&self) -> bool {
        self.aktiv && (self.freigaberecht || self.rolle == Rolle::Admin)
    }
}

/// Who changes something inside a company account.
#[derive(Debug, Clone)]
pub enum Akteur<'a> {
    /// A user of the customer, already signed in.
    Benutzer(Uuid),
    /// PPC, admin level 2.
    Ppc(&'a Admin),
}

// ------------------------------------------------------------ Reading

/// Reads an account and locks it for this transaction. The lock puts all changes of a customer in
/// order: two simultaneous orders cannot use the same limit or budget twice (chapter 47, 6.1).
pub fn konto_sperren<C: GenericClient>(c: &mut C, nr: &str) -> Result<Konto, String> {
    let r = c
        .query_opt(
            "SELECT kundennummer, art, direktkunde, name, uid, bestaetigt_am IS NOT NULL,
                    rechnungskauf, sofortannahme, bestellgrenze_cent, zahlungsziel_tage,
                    skonto_bp, skonto_tage, budget_monat_cent, gesperrt_grund
               FROM kunde.konto WHERE kundennummer = $1 FOR UPDATE",
            &[&nr],
        )
        .map_err(db)?
        .ok_or_else(|| format!("Kunde {nr} unbekannt"))?;
    Ok(Konto {
        kundennummer: r.get(0),
        art: lesen(&r, 1, Kundenart::aus_text)?,
        direktkunde: r.get(2),
        name: r.get(3),
        uid: r.get(4),
        bestaetigt: r.get(5),
        regel: Regel {
            rechnungskauf: r.get(6),
            sofortannahme: r.get(7),
            bestellgrenze: Cent(r.get(8)),
            zahlungsziel_tage: r.get(9),
            skonto: Bp(r.get::<_, i32>(10).into()),
            skonto_tage: r.get(11),
        },
        budget_monat: r.get::<_, Option<i64>>(12).map(Cent),
        gesperrt: r
            .get::<_, Option<String>>(13)
            .and_then(|t| Sperrgrund::aus_text(&t)),
    })
}

fn lesen<T>(r: &Row, i: usize, f: fn(&str) -> Option<T>) -> Result<T, String> {
    let t: String = r.get(i);
    f(&t).ok_or_else(|| format!("unbekannter Wert {t}"))
}

/// All users of a customer, including inactive ones.
pub fn benutzer<C: GenericClient>(c: &mut C, nr: &str) -> Result<Vec<Benutzer>, String> {
    c.query(
        "SELECT id, kundennummer, name, rolle, freigaberecht, budget_monat_cent, aktiv
           FROM kunde.benutzer WHERE kundennummer = $1 ORDER BY angelegt, id",
        &[&nr],
    )
    .map_err(db)?
    .iter()
    .map(|r| {
        Ok(Benutzer {
            id: r.get(0),
            kundennummer: r.get(1),
            name: r.get(2),
            rolle: lesen(r, 3, Rolle::aus_text)?,
            freigaberecht: r.get(4),
            budget_monat: r.get::<_, Option<i64>>(5).map(Cent),
            aktiv: r.get(6),
        })
    })
    .collect()
}

/// An active address of exactly this customer (KON-06: never one of another customer).
pub fn adresse<C: GenericClient>(c: &mut C, nr: &str, id: Uuid) -> Result<Adresse, String> {
    let r = c
        .query_opt(
            "SELECT art, name, zusatz, strasse, plz, ort, land FROM kunde.adresse
              WHERE kundennummer = $1 AND id = $2 AND aktiv",
            &[&nr, &id],
        )
        .map_err(db)?
        .ok_or("Adresse unbekannt")?;
    Ok(Adresse {
        art: lesen(&r, 0, Adressart::aus_text)?,
        name: r.get(1),
        zusatz: r.get(2),
        strasse: r.get(3),
        plz: r.get(4),
        ort: r.get(5),
        land: r.get(6),
    })
}

// ------------------------------------------------------------ Account

/// Creates a customer with owner and billing address (KUNDE_ANGELEGT, admin level 2). The account
/// cannot order yet: it needs [`bestaetigen`] and invoice purchase in [`regel_setzen`].
pub fn anlegen<C: GenericClient>(
    c: &mut C,
    k: &NeuerKunde,
    a: &Admin,
    z: &Zeit,
) -> Result<Angelegt, String> {
    if k.rechnungsadresse.art != Adressart::Rechnung {
        return Err("Rechnungsadresse fehlt".into());
    }
    let nr: String = c
        .query_one(
            "INSERT INTO katalog.customer_ref (id) VALUES (katalog.next_code('customer')) RETURNING id",
            &[],
        )
        .map_err(db)?
        .get(0);
    c.execute(
        "INSERT INTO kunde.konto (kundennummer, art, direktkunde, name, uid, angelegt, geaendert)
         VALUES ($1, $2, $3, $4, $5, $6, $6)",
        &[
            &nr,
            &k.art.als_text(),
            &k.direktkunde,
            &k.name,
            &k.uid,
            &z.jetzt,
        ],
    )
    .map_err(|e| {
        let t = db(e);
        if t.contains("konto_uid") {
            "Diese UID hat schon ein anderer Kunde".into()
        } else {
            t
        }
    })?;
    // Chapter 20: the owner has the approval right from the start.
    let inhaber = Uuid::new_v4();
    c.execute(
        "INSERT INTO kunde.benutzer (id, kundennummer, name, email, rolle, freigaberecht,
             freigabe_seit, freigabe_von, angelegt)
         VALUES ($1, $2, $3, $4, 'inhaber', true, $5, 'Anlage', $5)",
        &[&inhaber, &nr, &k.inhaber_name, &k.inhaber_email, &z.jetzt],
    )
    .map_err(db)?;
    let adr = adresse_einfuegen(c, &nr, &k.rechnungsadresse)?;
    let inhalt = json!({"kunde": nr, "art": k.art.als_text(), "direktkunde": k.direktkunde});
    let ev = admin_aktion(
        c,
        a,
        2,
        "kunde.anlegen",
        "Kunde angelegt",
        &bezug(&nr),
        inhalt.clone(),
        z,
    )?;
    buchen(
        c,
        "KUNDE_ANGELEGT",
        &bezug(&nr),
        &inhalt,
        &a.name,
        z,
        Some(ev),
    )?;
    Ok(Angelegt {
        kundennummer: nr,
        inhaber,
        rechnungsadresse: adr,
    })
}

fn adresse_einfuegen<C: GenericClient>(c: &mut C, nr: &str, a: &Adresse) -> Result<Uuid, String> {
    let id = Uuid::new_v4();
    c.execute(
        "INSERT INTO kunde.adresse (id, kundennummer, art, name, zusatz, strasse, plz, ort, land)
         VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9)",
        &[
            &id,
            &nr,
            &a.art.als_text(),
            &a.name,
            &a.zusatz,
            &a.strasse,
            &a.plz,
            &a.ort,
            &a.land,
        ],
    )
    .map_err(db)?;
    Ok(id)
}

/// Checks that the actor may manage the account (chapter 20) and returns his name for the journal.
/// Customers appear there only with their user id.
fn verwalter<C: GenericClient>(
    c: &mut C,
    nr: &str,
    wer: &Akteur<'_>,
    rollen: &[Rolle],
) -> Result<String, String> {
    match wer {
        Akteur::Ppc(a) => Ok(a.name.clone()),
        Akteur::Benutzer(id) => benutzer(c, nr)?
            .iter()
            .find(|b| b.id == *id && b.aktiv && rollen.contains(&b.rolle))
            .map(|b| b.id.to_string())
            .ok_or_else(|| "keine Berechtigung".into()),
    }
}

/// Adds an address. Old orders keep the address they were placed with.
pub fn adresse_anlegen<C: GenericClient>(
    c: &mut C,
    nr: &str,
    a: &Adresse,
    wer: &Akteur<'_>,
) -> Result<Uuid, String> {
    konto_sperren(c, nr)?;
    verwalter(c, nr, wer, &[Rolle::Inhaber, Rolle::Admin])?;
    adresse_einfuegen(c, nr, a)
}

/// Adds a user to a company account. A private account has only its owner.
#[allow(clippy::too_many_arguments)]
pub fn benutzer_anlegen<C: GenericClient>(
    c: &mut C,
    nr: &str,
    name: &str,
    email: &str,
    rolle: Rolle,
    budget_monat: Option<Cent>,
    wer: &Akteur<'_>,
    z: &Zeit,
) -> Result<Uuid, String> {
    if konto_sperren(c, nr)?.art != Kundenart::Firma {
        return Err("Weitere Benutzer gibt es nur im Firmenkonto".into());
    }
    verwalter(c, nr, wer, &[Rolle::Inhaber, Rolle::Admin])?;
    // Customers add users only while PPC can be reached (A-AUF-10); PPC itself at any time.
    if matches!(wer, Akteur::Benutzer(_)) {
        let naechste = vorgabe::erreichbarkeit(c)?.naechste_oeffnung(z.jetzt)?;
        if naechste != z.jetzt {
            return Err(format!(
                "Neue Benutzer lassen sich wieder ab {} anlegen",
                vorgabe::ortszeit(naechste)?
            ));
        }
    }
    let id = Uuid::new_v4();
    c.execute(
        "INSERT INTO kunde.benutzer (id, kundennummer, name, email, rolle, budget_monat_cent, angelegt)
         VALUES ($1, $2, $3, $4, $5, $6, $7)",
        &[
            &id,
            &nr,
            &name,
            &email,
            &rolle.als_text(),
            &budget_monat.map(|b| b.0),
            &z.jetzt,
        ],
    )
    .map_err(|e| {
        let t = db(e);
        if t.contains("benutzer_email") {
            "Diese E-Mail-Adresse gibt es im Konto schon".into()
        } else if t.contains("benutzer_ein_inhaber") {
            "Das Konto hat schon einen Inhaber".into()
        } else {
            t
        }
    })?;
    Ok(id)
}

/// Sets the budgets (SV-05): `benutzer` = one user, `None` = joint pot of the company.
/// A budget of `None` means no limit, 0 means every order needs approval.
pub fn budget_setzen<C: GenericClient>(
    c: &mut C,
    nr: &str,
    benutzer: Option<Uuid>,
    budget: Option<Cent>,
    wer: &Akteur<'_>,
) -> Result<(), String> {
    if konto_sperren(c, nr)?.art != Kundenart::Firma {
        return Err("Budgets gibt es nur im Firmenkonto".into());
    }
    verwalter(c, nr, wer, &[Rolle::Inhaber, Rolle::Admin])?;
    let budget = budget.map(|b| b.0);
    let n = match benutzer {
        Some(id) => c.execute(
            "UPDATE kunde.benutzer SET budget_monat_cent = $3 WHERE kundennummer = $1 AND id = $2",
            &[&nr, &id, &budget],
        ),
        None => c.execute(
            "UPDATE kunde.konto SET budget_monat_cent = $2 WHERE kundennummer = $1",
            &[&nr, &budget],
        ),
    }
    .map_err(db)?;
    if n == 1 {
        Ok(())
    } else {
        Err("Benutzer unbekannt".into())
    }
}

/// Deactivates a user, e.g. when an employee leaves. The owner stays.
pub fn benutzer_deaktivieren<C: GenericClient>(
    c: &mut C,
    nr: &str,
    benutzer: Uuid,
    wer: &Akteur<'_>,
) -> Result<(), String> {
    konto_sperren(c, nr)?;
    verwalter(c, nr, wer, &[Rolle::Inhaber, Rolle::Admin])?;
    let n = c
        .execute(
            "UPDATE kunde.benutzer SET aktiv = false
              WHERE kundennummer = $1 AND id = $2 AND rolle <> 'inhaber'",
            &[&nr, &benutzer],
        )
        .map_err(db)?;
    if n == 1 {
        Ok(())
    } else {
        Err("Benutzer unbekannt oder Inhaber".into())
    }
}

/// Grants or withdraws the approval right (FREIGABERECHT_GEAENDERT). Only the owner or PPC;
/// a reader can never have it (VK-28).
pub fn freigaberecht_setzen<C: GenericClient>(
    c: &mut C,
    nr: &str,
    benutzer_id: Uuid,
    recht: bool,
    wer: &Akteur<'_>,
    z: &Zeit,
) -> Result<(), String> {
    konto_sperren(c, nr)?;
    let name = verwalter(c, nr, wer, &[Rolle::Inhaber])?;
    let b = benutzer(c, nr)?
        .into_iter()
        .find(|b| b.id == benutzer_id && b.aktiv)
        .ok_or("Benutzer unbekannt")?;
    if recht && b.rolle == Rolle::Leser {
        return Err("Ein Leser kann kein Freigaberecht haben".into());
    }
    if b.freigaberecht == recht {
        return Ok(());
    }
    c.execute(
        "UPDATE kunde.benutzer SET freigaberecht = $2,
                freigabe_seit = CASE WHEN $2 THEN $3::timestamptz END,
                freigabe_von = CASE WHEN $2 THEN $4::text END
          WHERE id = $1",
        &[&benutzer_id, &recht, &z.jetzt, &name],
    )
    .map_err(db)?;
    let inhalt = json!({"kunde": nr, "benutzer": benutzer_id.to_string(), "freigaberecht": recht});
    let refs = match wer {
        Akteur::Ppc(a) => Some(admin_aktion(
            c,
            a,
            2,
            "kunde.freigaberecht",
            "Freigaberecht im Auftrag des Kunden",
            &bezug(nr),
            inhalt.clone(),
            z,
        )?),
        Akteur::Benutzer(_) => None,
    };
    buchen(
        c,
        "FREIGABERECHT_GEAENDERT",
        &bezug(nr),
        &inhalt,
        &name,
        z,
        refs,
    )?;
    Ok(())
}

/// Confirms the account (SV-01, KONTO_BESTAETIGT). Without it there is no order.
pub fn bestaetigen<C: GenericClient>(
    c: &mut C,
    nr: &str,
    weg: Weg,
    a: &Admin,
    z: &Zeit,
) -> Result<(), String> {
    if konto_sperren(c, nr)?.bestaetigt {
        return Err("Konto ist schon bestätigt".into());
    }
    c.execute(
        "UPDATE kunde.konto SET bestaetigt_weg = $2, bestaetigt_am = $3, geaendert = $3
          WHERE kundennummer = $1",
        &[&nr, &weg.als_text(), &z.jetzt],
    )
    .map_err(db)?;
    let inhalt = json!({"kunde": nr, "weg": weg.als_text()});
    let ev = admin_aktion(
        c,
        a,
        2,
        "kunde.bestaetigen",
        "Konto bestätigt",
        &bezug(nr),
        inhalt.clone(),
        z,
    )?;
    buchen(
        c,
        "KONTO_BESTAETIGT",
        &bezug(nr),
        &inhalt,
        &a.name,
        z,
        Some(ev),
    )?;
    Ok(())
}

/// Sets the terms (admin level 3 with passkey, KUNDENREGEL_GEAENDERT). Orders already placed keep
/// the terms they were placed with.
pub fn regel_setzen<C: GenericClient>(
    c: &mut C,
    nr: &str,
    neu: &Regel,
    grund: &str,
    a: &Admin,
    z: &Zeit,
) -> Result<(), String> {
    let alt = konto_sperren(c, nr)?.regel;
    if neu.sofortannahme && !neu.rechnungskauf {
        return Err("Sofortannahme braucht den Rechnungskauf".into());
    }
    if alt == *neu {
        return Ok(());
    }
    let skonto = i32::try_from(neu.skonto.0).map_err(|_| "Skonto zu groß")?;
    c.execute(
        "UPDATE kunde.konto SET rechnungskauf = $2, sofortannahme = $3, bestellgrenze_cent = $4,
                zahlungsziel_tage = $5, skonto_bp = $6, skonto_tage = $7, geaendert = $8
          WHERE kundennummer = $1",
        &[
            &nr,
            &neu.rechnungskauf,
            &neu.sofortannahme,
            &neu.bestellgrenze.0,
            &neu.zahlungsziel_tage,
            &skonto,
            &neu.skonto_tage,
            &z.jetzt,
        ],
    )
    .map_err(db)?;
    regel_buchen(
        c,
        nr,
        json!({"kunde": nr, "alt": alt.als_json(), "neu": neu.als_json()}),
        grund,
        a,
        z,
    )
}

fn regel_buchen<C: GenericClient>(
    c: &mut C,
    nr: &str,
    inhalt: Value,
    grund: &str,
    a: &Admin,
    z: &Zeit,
) -> Result<(), String> {
    let ev = admin_aktion(c, a, 3, "kunde.regel", grund, &bezug(nr), inhalt.clone(), z)?;
    buchen(
        c,
        "KUNDENREGEL_GEAENDERT",
        &bezug(nr),
        &inhalt,
        &a.name,
        z,
        Some(ev),
    )?;
    Ok(())
}

/// Higher limits per order that PPC agreed with one customer (A-AUF-11). `None` = general limit.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Vereinbarung {
    /// Gross.
    pub betrag: Option<Cent>,
    pub volumen_cm3: Option<i64>,
    pub gewicht_g: Option<i64>,
    /// Last day on which orders can use it.
    pub gueltig_bis: Date,
}

/// Sets, replaces or (with `None`) ends the agreement (admin level 3, KUNDENREGEL_GEAENDERT).
pub fn vereinbarung_setzen<C: GenericClient>(
    c: &mut C,
    nr: &str,
    v: Option<&Vereinbarung>,
    grund: &str,
    a: &Admin,
    z: &Zeit,
) -> Result<(), String> {
    konto_sperren(c, nr)?;
    c.execute(
        "DELETE FROM kunde.vereinbarung WHERE kundennummer = $1",
        &[&nr],
    )
    .map_err(db)?;
    if let Some(v) = v {
        c.execute(
            "INSERT INTO kunde.vereinbarung (kundennummer, betrag_cent, volumen_cm3, gewicht_g,
                 gueltig_bis) VALUES ($1, $2, $3, $4, $5)",
            &[
                &nr,
                &v.betrag.map(|b| b.0),
                &v.volumen_cm3,
                &v.gewicht_g,
                &v.gueltig_bis,
            ],
        )
        .map_err(db)?;
    }
    let inhalt = v.map(|v| {
        json!({
            "betrag_cent": v.betrag.map(|b| b.0.to_string()),
            "volumen_cm3": v.volumen_cm3.map(|x| x.to_string()),
            "gewicht_g": v.gewicht_g.map(|x| x.to_string()),
            "gueltig_bis": v.gueltig_bis.to_string(),
        })
    });
    regel_buchen(
        c,
        nr,
        json!({"kunde": nr, "vereinbarung": inhalt}),
        grund,
        a,
        z,
    )
}

/// What a customer condition applies to.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Geltung<'a> {
    Alles,
    Gruppe(&'a str),
    Artikel(&'a str),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kondition {
    Rabatt(Bp),
    /// Agreed net price per unit, only for a single article.
    Festpreis(Cent),
}

/// Sets, replaces or (with `None`) removes a price condition (admin level 3).
pub fn kondition_setzen<C: GenericClient>(
    c: &mut C,
    nr: &str,
    fuer: Geltung<'_>,
    kondition: Option<Kondition>,
    grund: &str,
    a: &Admin,
    z: &Zeit,
) -> Result<(), String> {
    konto_sperren(c, nr)?;
    let (artikel, gruppe) = match fuer {
        Geltung::Alles => (None, None),
        Geltung::Gruppe(g) => (None, Some(g)),
        Geltung::Artikel(n) => (Some(n), None),
    };
    c.execute(
        "DELETE FROM preis.kundenkondition WHERE kundennummer = $1
            AND artikelnummer IS NOT DISTINCT FROM $2 AND gruppe_id IS NOT DISTINCT FROM $3",
        &[&nr, &artikel, &gruppe],
    )
    .map_err(db)?;
    let (rabatt, festpreis) = match kondition {
        Some(Kondition::Rabatt(b)) => (
            Some(i32::try_from(b.0).map_err(|_| "Rabatt zu groß")?),
            None,
        ),
        Some(Kondition::Festpreis(p)) => (None, Some(p.0)),
        None => (None, None),
    };
    if kondition.is_some() {
        c.execute(
            "INSERT INTO preis.kundenkondition (kundennummer, artikelnummer, gruppe_id, rabatt_bp,
                 festpreis_netto_cent) VALUES ($1, $2, $3, $4, $5)",
            &[&nr, &artikel, &gruppe, &rabatt, &festpreis],
        )
        .map_err(db)?;
    }
    regel_buchen(
        c,
        nr,
        json!({"kunde": nr, "artikelnummer": artikel, "gruppe": gruppe, "rabatt_bp": rabatt,
               "festpreis_netto_cent": festpreis.map(|p: i64| p.to_string())}),
        grund,
        a,
        z,
    )
}

/// Locks a customer: he can sign in but not order (KON-12, KUNDE_GESPERRT). `admin = None` is the
/// automatic lock of the dunning run (AP-7).
pub fn sperren<C: GenericClient>(
    c: &mut C,
    nr: &str,
    grund: Sperrgrund,
    admin: Option<&Admin>,
    z: &Zeit,
) -> Result<(), String> {
    if konto_sperren(c, nr)?.gesperrt.is_some() {
        return Err("Kunde ist schon gesperrt".into());
    }
    sperre_schreiben(c, nr, Some(grund), admin, z)
}

/// Lifts the lock (KUNDE_ENTSPERRT).
pub fn entsperren<C: GenericClient>(
    c: &mut C,
    nr: &str,
    admin: Option<&Admin>,
    z: &Zeit,
) -> Result<(), String> {
    if konto_sperren(c, nr)?.gesperrt.is_none() {
        return Err("Kunde ist nicht gesperrt".into());
    }
    sperre_schreiben(c, nr, None, admin, z)
}

fn sperre_schreiben<C: GenericClient>(
    c: &mut C,
    nr: &str,
    grund: Option<Sperrgrund>,
    admin: Option<&Admin>,
    z: &Zeit,
) -> Result<(), String> {
    let text = grund.map(Sperrgrund::als_text);
    c.execute(
        "UPDATE kunde.konto SET gesperrt_grund = $2, geaendert = $3,
                gesperrt_seit = CASE WHEN $2::text IS NOT NULL THEN $3::timestamptz END
          WHERE kundennummer = $1",
        &[&nr, &text, &z.jetzt],
    )
    .map_err(db)?;
    let inhalt = json!({"kunde": nr, "grund": text});
    let (typ, aktion, satz) = if grund.is_some() {
        ("KUNDE_GESPERRT", "kunde.sperren", "Kunde gesperrt")
    } else {
        ("KUNDE_ENTSPERRT", "kunde.entsperren", "Sperre aufgehoben")
    };
    let ev = match admin {
        Some(a) => Some(admin_aktion(
            c,
            a,
            2,
            aktion,
            satz,
            &bezug(nr),
            inhalt.clone(),
            z,
        )?),
        None => None,
    };
    let actor = admin.map_or("ppc-core", |a| a.name.as_str());
    buchen(c, typ, &bezug(nr), &inhalt, actor, z, ev)?;
    Ok(())
}

// ------------------------------------------------------------ Deletion request

/// What has to be settled before the deletion (chapter 39 rule 3).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Offen {
    /// Orders waiting for approval or accepted but not completed.
    pub bestellungen: Vec<String>,
    pub betrag: Cent,
}

/// Content of the confirmation to the customer: what was deleted, what is locked until when.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Loeschbestaetigung {
    pub benutzer: u64,
    pub adressen: u64,
    pub konditionen: u64,
    pub gesperrte_bestellungen: i64,
    pub gesperrte_belege: i64,
    /// `None`: there was nothing to keep, the customer is gone completely.
    pub gesperrt_bis: Option<Date>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Loeschung {
    Erledigt(Loeschbestaetigung),
    /// Nothing was deleted, something is still open.
    Offen(Offen),
}

/// What still stands in the way of a deletion.
pub fn offene_vorgaenge<C: GenericClient>(c: &mut C, nr: &str) -> Result<Offen, String> {
    let zeilen = c
        .query(
            "SELECT nummer, offen_cent FROM auftrag.bestellung
              WHERE kundennummer = $1 AND status IN ('wartet_firma', 'wartet_ppc', 'angenommen')
              ORDER BY nummer",
            &[&nr],
        )
        .map_err(db)?;
    Ok(Offen {
        bestellungen: zeilen.iter().map(|r| r.get(0)).collect(),
        betrag: Cent(zeilen.iter().map(|r| r.get::<_, i64>(1)).sum()),
    })
}

/// Deletion request (DSG-01, KUNDE_GELOESCHT).
///
/// * Class B (account, users, addresses, conditions) is deleted at once.
/// * Class A stays: orders without any personal data, documents and journal. The assignment of the
///   customer number to the person goes to `kunde_gesperrt` until the last retention period ends.
///   Without orders and documents nothing is kept.
/// * The deletion register keeps number, time, scope and hash of the request (rule 6).
///
/// `anfrage_sha256`: hash of the request as the customer sent it.
pub fn loeschen<C: GenericClient>(
    c: &mut C,
    nr: &str,
    anfrage_sha256: [u8; 32],
    admin: Option<&Admin>,
    z: &Zeit,
) -> Result<Loeschung, String> {
    let konto = konto_sperren(c, nr)?;
    let offen = offene_vorgaenge(c, nr)?;
    if !offen.bestellungen.is_empty() {
        return Ok(Loeschung::Offen(offen));
    }
    let r = c
        .query_one(
            "SELECT count(*), max(extract(year FROM datum))::int,
                    coalesce(bool_or(lieferland <> 'AT'), false)
               FROM auftrag.bestellung WHERE kundennummer = $1",
            &[&nr],
        )
        .map_err(db)?;
    let (bestellungen, jahr_b, oss): (i64, Option<i32>, bool) = (r.get(0), r.get(1), r.get(2));
    let r = c
        .query_one(
            "SELECT count(*), max(extract(year FROM datum))::int FROM beleg.beleg WHERE kunde = $1",
            &[&nr],
        )
        .map_err(db)?;
    let (belege, jahr_r): (i64, Option<i32>) = (r.get(0), r.get(1));
    let gesperrt_bis = match jahr_b.max(jahr_r) {
        Some(j) => {
            let j = i16::try_from(j).map_err(|e| e.to_string())?;
            let frist = if oss { FRIST_JAHRE_OSS } else { FRIST_JAHRE };
            Some(Date::new(j + frist, 12, 31).map_err(|e| e.to_string())?)
        }
        None => None,
    };
    if let Some(bis) = gesperrt_bis {
        c.execute(
            "INSERT INTO kunde_gesperrt.zuordnung (kundennummer, daten, gesperrt_am, frist_bis)
             SELECT k.kundennummer, jsonb_build_object(
                      'name', k.name, 'uid', k.uid, 'art', k.art,
                      'rechnungsadressen', (SELECT coalesce(jsonb_agg(to_jsonb(a) - 'id' - 'kundennummer'), '[]')
                          FROM kunde.adresse a WHERE a.kundennummer = k.kundennummer AND a.art = 'rechnung'),
                      'bestellungen', (SELECT coalesce(jsonb_agg(to_jsonb(g)), '[]')
                          FROM auftrag.angaben g JOIN auftrag.bestellung b ON b.nummer = g.bestellung
                         WHERE b.kundennummer = k.kundennummer)),
                    $2, $3
               FROM kunde.konto k WHERE k.kundennummer = $1",
            &[&nr, &z.jetzt, &bis],
        )
        .map_err(db)?;
    }
    c.execute(
        "DELETE FROM auftrag.angaben WHERE bestellung IN
            (SELECT nummer FROM auftrag.bestellung WHERE kundennummer = $1)",
        &[&nr],
    )
    .map_err(db)?;
    let mut weg = |tabelle: &str| {
        c.execute(
            &format!("DELETE FROM {tabelle} WHERE kundennummer = $1"),
            &[&nr],
        )
        .map_err(db)
    };
    let konditionen = weg("preis.kundenkondition")? + weg("kunde.vereinbarung")?;
    let adressen = weg("kunde.adresse")?;
    let benutzer = weg("kunde.benutzer")?;
    weg("kunde.konto")?;

    let umfang = json!({
        "benutzer": benutzer, "adressen": adressen, "konditionen": konditionen,
        "gesperrte_bestellungen": bestellungen, "gesperrte_belege": belege,
    });
    let inhalt = json!({
        "kunde": nr,
        "art": konto.art.als_text(),
        "umfang": umfang,
        "gesperrt_bis": gesperrt_bis.map(|d| d.to_string()),
    });
    let refs = match admin {
        Some(a) => Some(admin_aktion(
            c,
            a,
            2,
            "kunde.loeschen",
            "Löschantrag des Kunden",
            &bezug(nr),
            inhalt.clone(),
            z,
        )?),
        None => None,
    };
    let actor = admin.map_or("ppc-core", |a| a.name.as_str());
    let ev = buchen(c, "KUNDE_GELOESCHT", &bezug(nr), &inhalt, actor, z, refs)?;
    c.execute(
        "INSERT INTO kunde.loeschregister (kundennummer, zeitpunkt, umfang, anfrage_sha256,
             gesperrt_bis, event_id) VALUES ($1, $2, $3, $4, $5, $6)",
        &[
            &nr,
            &z.jetzt,
            &umfang,
            &&anfrage_sha256[..],
            &gesperrt_bis,
            &ev,
        ],
    )
    .map_err(db)?;
    Ok(Loeschung::Erledigt(Loeschbestaetigung {
        benutzer,
        adressen,
        konditionen,
        gesperrte_bestellungen: bestellungen,
        gesperrte_belege: belege,
        gesperrt_bis,
    }))
}

/// Daily run: removes locked assignments whose retention period is over (chapter 39 rule 7).
/// The database itself refuses to delete one before its date. Result: the customer numbers.
pub fn gesperrte_aufraeumen<C: GenericClient>(c: &mut C, z: &Zeit) -> Result<Vec<String>, String> {
    Ok(c.query(
        "DELETE FROM kunde_gesperrt.zuordnung WHERE frist_bis < $1 RETURNING kundennummer",
        &[&z.datum],
    )
    .map_err(db)?
    .iter()
    .map(|r| r.get(0))
    .collect())
}
