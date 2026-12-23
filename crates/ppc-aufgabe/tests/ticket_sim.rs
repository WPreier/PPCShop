//! Ticket client against the independent simulator `ticket-sim` from ShopTest (RF-30, RF-33,
//! RAU-13). Started by `ci/ticket-test.sh`; without `PPC_TICKETSIM_URL` skipped.
//!
//! The tests share one simulator with one fault switch: run with `--test-threads=1`.
#![allow(clippy::unwrap_used)]

mod gemeinsam;

use gemeinsam::{TestDb, minuten, start};
use jiff::Timestamp;
use ppc_aufgabe::Prioritaet;
use ppc_aufgabe::ticket::{self, Api, Bericht, Einstellung};
use serde_json::{Value, json};

struct Sim {
    url: String,
    agent: ppc_netz::ureq::Agent,
    api: Api,
}

impl Sim {
    fn neu() -> Option<Self> {
        let Ok(url) = std::env::var("PPC_TICKETSIM_URL") else {
            eprintln!("übersprungen: PPC_TICKETSIM_URL nicht gesetzt");
            return None;
        };
        let g = std::env::var("PPC_TICKETSIM_GEHEIMNIS").unwrap();
        Some(Sim {
            api: Api::neu(&url, g.into_bytes(), None).unwrap(),
            agent: ppc_netz::client(&ppc_netz::Einstellung::default()).unwrap(),
            url,
        })
    }

    fn steuer(&self, weg: &str, k: Value) {
        let mut a = self
            .agent
            .post(format!("{}/steuer/{weg}", self.url))
            .header("content-type", "application/json")
            .send(k.to_string().as_bytes())
            .unwrap();
        assert!(
            a.status().is_success(),
            "{weg}: {:?}",
            ppc_netz::koerper(&mut a, 999)
        );
    }

    fn stoerung(&self, art: &str) {
        self.steuer("stoerung", json!({"art": art, "anzahl": 1}));
    }

    /// Tickets of the simulator whose reference starts with the number of the point.
    fn tickets(&self, punkt: &str) -> Vec<Value> {
        let mut a = self
            .agent
            .get(format!("{}/steuer/tickets", self.url))
            .call()
            .unwrap();
        let l: Vec<Value> =
            serde_json::from_slice(&ppc_netz::koerper(&mut a, 1 << 20).unwrap()).unwrap();
        l.into_iter()
            .filter(|t| t["shop_ref"].as_str().unwrap().starts_with(punkt))
            .collect()
    }

    fn lauf(&self, d: &mut TestDb, t: Timestamp) -> Bericht {
        let e = Einstellung::neu("PPC-1", Some("https://admin.invalid")).unwrap();
        ticket::senden(&mut d.c, &self.api, &e, t).unwrap()
    }
}

macro_rules! aufbau {
    () => {
        match (Sim::neu(), TestDb::neu()) {
            (Some(s), Some(d)) => (s, d),
            _ => return,
        }
    };
}

fn vormerken(d: &mut TestDb) {
    d.c.execute("UPDATE aufgabe.ticket SET pruefen = true", &[])
        .unwrap();
}

fn id(t: &Value) -> &str {
    t["ticket_id"].as_str().unwrap()
}

/// RF-33: the admin decides, the ticket is closed automatically and marked as done.
#[test]
fn rf_33_erledigt_im_shop_schliesst_das_ticket() {
    let (s, mut d) = aufbau!();
    let t = start(2031);
    s.api.gesund().unwrap();
    let nr = d.melden("BESTELLUNG:B-77", Prioritaet::Dringend, t);
    assert_eq!(s.lauf(&mut d, t).angelegt, 1);
    let x = &s.tickets(&nr)[0];
    assert_eq!(x["prioritaet"], "P2");
    assert_eq!(x["kategorie"], "shop_admin_decision");
    assert_eq!(x["bezug"]["id"], "B-77");
    // ID and link are shown with the point.
    let a = &ticket::anzeige(&mut d.c).unwrap()[&nr];
    assert_eq!(a.it_ticket_id.as_deref(), Some(id(x)));
    assert!(a.link.as_ref().unwrap().starts_with("https://"));
    // Nothing to do in the second run.
    assert_eq!(s.lauf(&mut d, t + minuten(1)), Bericht::default());

    d.erledigen(&nr, t + minuten(2));
    assert_eq!(s.lauf(&mut d, t + minuten(3)).abgeschlossen, 1);
    assert_eq!(d.lage(&nr), format!("geschlossen [{nr}=erledigt]"));
    let x = &s.tickets(&nr)[0];
    assert_eq!(x["status"], "erledigt");
    assert_eq!(
        x["fazit"],
        "Im Shop entschieden: ersatz bestaetigen, wolfgang, 01.02.2031 09:02"
    );
    assert_eq!(
        d.text(
            "SELECT convert_from(payload_kanon, 'UTF8')::jsonb->>'ticket_id' FROM journal.ereignis
              WHERE event_type = 'AUFGABE_ABGESCHLOSSEN'"
        ),
        id(x)
    );
    // Final closing at night: read by the regular reconciliation, no follow-up ticket.
    s.steuer("archivlauf", json!({}));
    assert_eq!(s.lauf(&mut d, t + minuten(7 * 60)).folgetickets, 0);
    assert_eq!(d.lage(&nr), format!("geschlossen [{nr}=geschlossen]"));
}

/// RF-30: closed in the ticket system without a decision in the shop.
#[test]
fn rf_30_ohne_entscheidung_bleibt_der_punkt_offen() {
    let (s, mut d) = aufbau!();
    let t = start(2032);
    let nr = d.melden("BESTELLUNG:B-1", Prioritaet::Normal, t);
    s.lauf(&mut d, t);
    let erste = id(&s.tickets(&nr)[0]).to_string();
    // Only scheduled: take it back.
    s.steuer("ticket", json!({"ticket_id": erste, "handlung": "fertig"}));
    vormerken(&mut d);
    assert_eq!(s.lauf(&mut d, t).wieder_geoeffnet, 1);
    assert_eq!(s.tickets(&nr)[0]["status"], "offen");
    assert_eq!(d.lage(&nr), format!("angelegt [{nr}=offen]"));
    // Final: exactly one follow-up ticket with its own reference, created in the same run.
    s.steuer("ticket", json!({"ticket_id": erste, "handlung": "fertig"}));
    s.steuer("archivlauf", json!({}));
    vormerken(&mut d);
    let b = s.lauf(&mut d, t);
    assert_eq!((b.folgetickets, b.angelegt), (1, 1));
    let l = s.tickets(&nr);
    assert_eq!(l.len(), 2);
    assert_eq!(l[1]["shop_ref"], format!("{nr}.2"));
    assert!(l[1]["text"].as_str().unwrap().contains(&erste));
    // A repeated report about the predecessor has no effect.
    vormerken(&mut d);
    assert_eq!(s.lauf(&mut d, t).folgetickets, 0);
    assert_eq!(s.tickets(&nr).len(), 2);
    assert_eq!(d.text("SELECT status FROM aufgabe.punkt"), "offen");
    // The decision closes the follow-up ticket.
    d.erledigen(&nr, t);
    s.lauf(&mut d, t);
    assert_eq!(
        d.lage(&nr),
        format!("geschlossen [{nr}=geschlossen {nr}.2=erledigt]")
    );
    assert_eq!(d.text("SELECT it_ticket_id FROM aufgabe.punkt"), id(&l[1]));
}

/// The ticket was created, the answer was lost: never a second ticket.
#[test]
fn verlorene_antwort_ergibt_kein_zweites_ticket() {
    let (s, mut d) = aufbau!();
    let t = start(2033);
    let a = d.melden("BESTELLUNG:B-1", Prioritaet::Normal, t);
    s.stoerung("antwort_verloren");
    assert_eq!(s.lauf(&mut d, t).fehler.len(), 1);
    assert_eq!(d.lage(&a), format!("ausstehend [{a}=neu]"));
    assert_eq!(s.lauf(&mut d, t + minuten(1)).angelegt, 1);
    assert_eq!(s.tickets(&a).len(), 1);
    // The same, but the admin decides before the repetition.
    let b = d.melden("BESTELLUNG:B-2", Prioritaet::Normal, t);
    s.stoerung("unsinn");
    s.lauf(&mut d, t + minuten(1));
    d.erledigen(&b, t + minuten(1));
    assert_eq!(s.lauf(&mut d, t + minuten(2)).abgeschlossen, 1);
    let l = s.tickets(&b);
    assert_eq!((l.len(), &l[0]["status"]), (1, &json!("erledigt")));
    // Lost answer when closing: the repetition changes nothing.
    d.erledigen(&a, t + minuten(2));
    s.stoerung("antwort_verloren");
    assert_eq!(s.lauf(&mut d, t + minuten(2)).fehler.len(), 1);
    assert_eq!(s.lauf(&mut d, t + minuten(3)).abgeschlossen, 1);
    assert_eq!(s.tickets(&a)[0]["bearbeitung"].as_array().unwrap().len(), 1);
}

#[test]
fn ausfall_stoppt_den_lauf() {
    let (s, mut d) = aufbau!();
    let t = start(2034);
    let a = d.melden("BESTELLUNG:B-1", Prioritaet::Kritisch, t);
    let b = d.melden("BESTELLUNG:B-2", Prioritaet::Normal, t);
    for (i, art) in ["datenbank_aus", "drosseln", "gesperrt"].iter().enumerate() {
        s.stoerung(art);
        // One attempt per run, although two tickets wait.
        let r = s.lauf(&mut d, t + minuten(i64::try_from(i).unwrap() * 20));
        assert_eq!((r.fehler.len(), r.angelegt), (1, 0), "{art}");
        assert!(s.tickets(&a).is_empty() && s.tickets(&b).is_empty());
    }
    assert_eq!(s.lauf(&mut d, t + minuten(90)).angelegt, 2);
    assert_eq!(s.tickets(&a)[0]["prioritaet"], "P1");
}

/// Deadline or priority changed: one comment, never twice.
#[test]
fn aenderung_wird_einmal_kommentiert() {
    let (s, mut d) = aufbau!();
    let t = start(2035);
    let nr = d.melden("BESTELLUNG:B-1", Prioritaet::Normal, t);
    s.lauf(&mut d, t);
    let anzahl = |s: &Sim| s.tickets(&nr)[0]["bearbeitung"].as_array().unwrap().len();
    // Same situation again: no comment.
    d.melden("BESTELLUNG:B-1", Prioritaet::Normal, t);
    assert_eq!(s.lauf(&mut d, t).kommentare, 0);
    // Refused: repeated later.
    d.melden("BESTELLUNG:B-1", Prioritaet::Dringend, t);
    s.stoerung("datenbank_aus");
    assert_eq!((s.lauf(&mut d, t).fehler.len(), anzahl(&s)), (1, 0));
    assert_eq!(
        (s.lauf(&mut d, t + minuten(1)).kommentare, anzahl(&s)),
        (1, 1)
    );
    // Unclear answer: the comment is there, so do not repeat it.
    d.melden("BESTELLUNG:B-1", Prioritaet::Kritisch, t);
    s.stoerung("antwort_verloren");
    s.lauf(&mut d, t + minuten(2));
    assert_eq!(
        (s.lauf(&mut d, t + minuten(9)).kommentare, anzahl(&s)),
        (0, 2)
    );
}
