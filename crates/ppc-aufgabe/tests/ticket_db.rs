//! Ticket queue and receiver without a ticket system: outage, signature, duplicates, rights.
#![allow(clippy::unwrap_used)]

mod gemeinsam;

use gemeinsam::{TestDb, minuten, start};
use jiff::Timestamp;
use ppc_aufgabe::Prioritaet;
use ppc_aufgabe::empfang::{PFAD, annehmen};
use ppc_aufgabe::ticket::{self, Api, Einstellung, signierzeile};
use ppc_db::postgres::NoTls;
use ppc_signer::protokoll::hmac_hex;
use serde_json::json;

const G: &[u8] = b"ticket-nach-shop-0123456789abcdefgh";

fn einstellung() -> Einstellung {
    Einstellung::neu("PPC-1", None).unwrap()
}

/// Nobody listens: the port was free a moment ago.
fn tot() -> Api {
    let l = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    let url = format!("http://{}", l.local_addr().unwrap());
    drop(l);
    Api::neu(&url, vec![b'x'; 32], None).unwrap()
}

#[test]
fn ausfall_haelt_die_warteschlange() {
    let Some(mut d) = TestDb::neu() else { return };
    let t = start(2027);
    let a = d.melden("AUFTRAG:1", Prioritaet::Dringend, t);
    let b = d.melden("AUFTRAG:2", Prioritaet::Normal, t);
    let api = tot();
    let r = ticket::senden(&mut d.c, &api, &einstellung(), t).unwrap();
    // The urgent point first; after the outage the run ends.
    assert_eq!(r.fehler.len(), 1);
    assert!(r.fehler[0].starts_with(&format!("{a}: Ticketsystem nicht erreichbar")));
    assert_eq!(d.lage(&a), format!("ausstehend [{a}=neu]"));
    assert_eq!(
        d.text("SELECT string_agg(shop_ref, ',') FROM aufgabe.ticket WHERE gesendet IS NOT NULL"),
        a
    );
    // Wait 1, 2, 4, 8, then 15 minutes.
    let warten = |d: &mut TestDb| {
        d.text(&format!(
            "SELECT extract(epoch FROM naechster - geaendert)::int / 60 FROM aufgabe.ticket WHERE shop_ref = '{a}'"
        ))
    };
    d.erledigen(&b, t);
    let mut jetzt = t;
    for soll in ["1", "2", "4", "8", "15", "15"] {
        assert_eq!(warten(&mut d), soll);
        jetzt += minuten(soll.parse().unwrap());
        ticket::senden(&mut d.c, &api, &einstellung(), jetzt).unwrap();
    }
    // Never sent: no ticket needed. Sent without an answer: the ticket may exist, so close it.
    assert_eq!(d.lage(&b), format!("entfaellt [{b}=neu]"));
    d.erledigen(&a, jetzt);
    assert_eq!(d.lage(&a), format!("schliessen [{a}=neu]"));
}

#[test]
fn nur_ein_lauf_gleichzeitig() {
    let Some(mut d) = TestDb::neu() else { return };
    let mut zweite = d.cfg.connect(NoTls).unwrap();
    zweite
        .execute("SELECT pg_advisory_lock($1)", &[&0x5050_4354_i64])
        .unwrap();
    let r = ticket::senden(&mut d.c, &tot(), &einstellung(), start(2027)).unwrap();
    assert!(r.belegt);
}

struct Anfrage {
    zeit: Timestamp,
    nonce: String,
    koerper: String,
    schluessel: Vec<u8>,
}

impl Anfrage {
    fn neu(id: &str, event: &str, shop_ref: &str, nonce: &str, zeit: Timestamp) -> Self {
        Anfrage {
            zeit,
            nonce: nonce.into(),
            koerper: json!({"id": id, "event": event, "zeit": zeit.to_string(),
                "daten": {"ticket_id": "27-0001", "shop_ref": shop_ref, "text": "Welcher Lieferant?"}})
            .to_string(),
            schluessel: G.to_vec(),
        }
    }

    fn senden(&self, d: &TestDb, jetzt: Timestamp) -> u16 {
        let zeit = self.zeit.as_second().to_string();
        let sig = hmac_hex(
            &self.schluessel,
            &signierzeile("POST", PFAD, &zeit, &self.nonce, self.koerper.as_bytes()),
        );
        annehmen(
            || {
                let mut c = d.cfg.connect(NoTls).map_err(|e| e.to_string())?;
                c.batch_execute("SET ROLE ppc_ticket").unwrap();
                Ok(c)
            },
            G,
            "POST",
            PFAD,
            &|n| match n {
                "X-PPC-Zeit" => Some(zeit.clone()),
                "X-PPC-Nonce" => Some(self.nonce.clone()),
                "X-PPC-Signatur" => Some(sig.clone()),
                _ => None,
            },
            self.koerper.as_bytes(),
            jetzt,
        )
        .unwrap()
    }
}

#[test]
fn empfang_prueft_und_legt_einmal_ab() {
    let Some(mut d) = TestDb::neu() else { return };
    let t = start(2027);
    let nr = d.melden("AUFTRAG:1", Prioritaet::Normal, t);
    ticket::vorbereiten(&mut d.c, t).unwrap();
    let neu = |id: &str, nonce: &str| Anfrage::neu(id, "ticket.antwort", &nr, nonce, t);

    let mut falsch = neu("m1", "nonce-0000000000-1");
    falsch.schluessel = b"shop-nach-ticket-0123456789abcdefgh".to_vec();
    assert_eq!(falsch.senden(&d, t), 401);
    assert_eq!(
        neu("m1", "nonce-0000000000-1").senden(&d, t + minuten(6)),
        401
    );
    assert_eq!(neu("m1", "kurz").senden(&d, t), 401);
    let mut kaputt = neu("m1", "nonce-0000000000-2");
    kaputt.koerper = r#"{"id":"m1","event":"x","daten":{}}"#.into();
    assert_eq!(kaputt.senden(&d, t), 400);
    kaputt.koerper = r#"{"id":"m1","event":"x","daten":{"shop_ref":"a","text":"\u0000"}}"#.into();
    assert_eq!(kaputt.senden(&d, t), 400);
    // Without a valid signature the database is never opened.
    let ohne_db = |m: &str, p: &str| {
        annehmen(|| panic!("Datenbank geöffnet"), G, m, p, &|_| None, b"", t).unwrap()
    };
    assert_eq!(
        (
            ohne_db("POST", "/x"),
            ohne_db("GET", PFAD),
            ohne_db("POST", PFAD)
        ),
        (404, 405, 401)
    );
    assert_eq!(d.text("SELECT count(*) FROM aufgabe.ticket_meldung"), "0");

    let gut = neu("m1", "nonce-0000000000-3");
    assert_eq!(gut.senden(&d, t), 204);
    assert_eq!(gut.senden(&d, t), 409); // replay
    // Repetition by the ticket system: same id, new nonce, no second entry.
    assert_eq!(neu("m1", "nonce-0000000000-4").senden(&d, t), 204);
    assert_eq!(d.text("SELECT count(*) FROM aufgabe.ticket_meldung"), "1");
    assert_eq!(d.text("SELECT pruefen FROM aufgabe.ticket"), "true");
    // Unknown reference: stored, no effect.
    let fremd = Anfrage::neu("m2", "ticket.neu", "shoplab-1", "nonce-0000000000-5", t);
    assert_eq!(fremd.senden(&d, t), 204);

    // The question appears with the point and does not change it.
    let api = tot();
    let r = ticket::senden(&mut d.c, &api, &einstellung(), t).unwrap();
    assert_eq!(r.rueckfragen, 1);
    let a = ticket::anzeige(&mut d.c).unwrap();
    assert_eq!(a[&nr].rueckfrage.as_deref(), Some("Welcher Lieferant?"));
    assert_eq!(d.text("SELECT status FROM aufgabe.punkt"), "offen");

    // Question after the decision: a new open point, otherwise nobody would see it.
    d.erledigen(&nr, t);
    assert_eq!(neu("m3", "nonce-0000000000-6").senden(&d, t), 204);
    ticket::senden(&mut d.c, &api, &einstellung(), t).unwrap();
    assert_eq!(
        d.text(
            "SELECT typ || ' ' || (daten->>'rueckfrage') FROM aufgabe.punkt WHERE status = 'offen'"
        ),
        "betrieb Welcher Lieferant?"
    );
    // Old nonces are deleted after 24 hours. Only the receiver has rights on them.
    d.c.batch_execute("RESET ROLE").unwrap();
    let spaeter = t + minuten(25 * 60);
    let m = Anfrage::neu("m4", "ticket.frist", &nr, "nonce-0000000000-7", spaeter);
    assert_eq!(m.senden(&d, spaeter), 204);
    assert_eq!(d.text("SELECT count(*) FROM aufgabe.ticket_nonce"), "1");
}

#[test]
fn empfaenger_darf_nur_ablegen() {
    let Some(d) = TestDb::neu() else { return };
    let mut c = d.cfg.connect(NoTls).unwrap();
    c.batch_execute("SET ROLE ppc_ticket").unwrap();
    for sql in [
        "SELECT * FROM aufgabe.punkt",
        "SELECT daten FROM aufgabe.ticket_meldung",
        "SELECT link FROM aufgabe.ticket",
        "UPDATE aufgabe.ticket SET status = 'geschlossen'",
        "DELETE FROM aufgabe.ticket_meldung",
        "SELECT * FROM journal.ereignis",
        "SELECT * FROM katalog.artikel",
    ] {
        let e = c.batch_execute(sql).unwrap_err();
        assert_eq!(
            e.code(),
            Some(&ppc_db::postgres::error::SqlState::INSUFFICIENT_PRIVILEGE),
            "{sql}"
        );
    }
}
