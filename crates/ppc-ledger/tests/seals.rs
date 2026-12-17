//! Co-Autor: OpenAI Codex
//! SEAL-01, SEAL-02. Kein Netzwerk und kein echter Schlüssel.
use hmac::{Hmac, Mac};
use ppc_ledger::seals::{Annahme, Antwort, Client, Fehler, Siegeldienst, Transport};
use ppc_netz::ureq::http::Request;
use serde_json::json;
use sha2::{Digest, Sha256};
use std::cell::RefCell;
use std::collections::{HashSet, VecDeque};
use uuid::Uuid;

#[derive(Default)]
struct Mock {
    nonces: RefCell<HashSet<String>>,
    antworten: RefCell<VecDeque<Antwort>>,
}
impl Transport for &Mock {
    fn senden(&self, r: Request<Vec<u8>>) -> Result<Antwort, Fehler> {
        let h = r.headers();
        let p = r.uri().path();
        assert_eq!(r.uri().host(), Some("seals.ppc.at"));
        if p == "/v1/gesund" {
            assert!(!h.contains_key("PPC-Client"));
            assert!(!h.contains_key("PPC-Signatur"));
        } else {
            assert_eq!(h["PPC-Client"], Uuid::nil().to_string());
            let nonce = h["PPC-Nonce"].to_str().expect("nonce");
            assert!(self.nonces.borrow_mut().insert(nonce.into()));
            let zeit = h["PPC-Zeit"].to_str().expect("Zeit");
            let mut mac = Hmac::<Sha256>::new_from_slice(&[42; 32]).expect("test");
            for teil in [r.method().as_str(), p, zeit, nonce] {
                mac.update(teil.as_bytes());
                mac.update(b"\n");
            }
            mac.update(hex::encode(Sha256::digest(r.body())).as_bytes());
            mac.verify_slice(&hex::decode(h["PPC-Signatur"].as_bytes()).expect("hex"))
                .map_err(|_| Fehler::Zugriff)?;
        }
        if p == "/v1/hashes" {
            assert_eq!(r.method(), "POST");
            assert_eq!(
                *r.body(),
                json!({"hashes":["ab".repeat(32)]}).to_string().into_bytes()
            );
        } else {
            assert_eq!(r.method(), "GET");
            assert!(r.body().is_empty());
            assert!(p == "/v1/gesund" || p == format!("/v1/nachweis/{}", "ab".repeat(32)));
        }
        self.antworten
            .borrow_mut()
            .pop_front()
            .ok_or(Fehler::Transport)
    }
}
#[test]
fn mock_annahme_wiederholung_und_nachweis() {
    let mock = Mock::default();
    let id = Uuid::nil();
    let client = Client::neu(id, [42; 32], &mock);
    let b = Annahme {
        mandant: id,
        hash: [0xab; 32],
        log: "seals.ppc.at/log/2026".into(),
        index: 0,
    };
    let hash = hex::encode(b.hash);
    let antwort = |status, v: serde_json::Value| {
        mock.antworten.borrow_mut().push_back(Antwort {
            status,
            retry_after: Some(7),
            daten: v.to_string().into_bytes(),
        })
    };
    antwort(200, json!({"status":"gesund","datenbank":"ok"}));
    client.gesund().expect("gesund");
    for _ in 0..2 {
        antwort(
            202,
            json!({"angenommen":[{"hash":hash,"log":b.log,"index":0}]}),
        );
        assert_eq!(client.einreichen(b.hash), Ok(b.clone()));
    }
    for status in [425, 429, 503] {
        antwort(status, json!({}));
        assert_eq!(
            client.nachweis(&b).expect_err("warten"),
            Fehler::Spaeter {
                status,
                sekunden: Some(7)
            }
        );
    }
    let mut v = json!({"format":"ppc-nachweis/1","hash":hash,"mandant":id,"log":b.log,"index":0,"groesse":1,"einschluss":[],"checkpoint":"MOCK"});
    antwort(200, v.clone());
    assert_eq!(client.nachweis(&b).expect("ungeprüft").0, v);
    v["mandant"] = json!(Uuid::new_v4());
    antwort(200, v);
    assert_eq!(client.nachweis(&b).expect_err("fremd"), Fehler::Protokoll);
    assert_eq!(
        Client::neu(id, [1; 32], &mock).einreichen(b.hash),
        Err(Fehler::Zugriff)
    );
    assert_eq!(client.einreichen(b.hash), Err(Fehler::Transport));
}
