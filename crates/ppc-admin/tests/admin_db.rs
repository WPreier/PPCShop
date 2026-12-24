//! ADM-01: Registration with passkey, four admin levels, rejections (Migration 0010; ShopPlan,
//! chap. 13, 41 §4, O-30, O-82).
//!
//! A software authenticator (ES256 and Ed25519 via AWS-LC) plays Windows Hello or the FIDO2 key.
//! Needs `PPC_TEST_DATABASE_URL` (Superuser), otherwise skipped; with `PPC_DB_PFLICHT=1` Duty.

#![allow(clippy::unwrap_used)]

use std::net::IpAddr;
use std::sync::Arc;

use aws_lc_rs::rand::SystemRandom;
use aws_lc_rs::signature::{self, EcdsaKeyPair, Ed25519KeyPair, KeyPair};
use jiff::{SignedDuration, Timestamp};
use postgres::{Client, NoTls};
use ppc_admin::b64;
use ppc_admin::cbor::{Wert, schreiben};
use ppc_admin::dienst::{self, Anfrage, Antwort, Dienst, Einstellung, Maschine, PROTOKOLL_ADMIN};
use ppc_admin::netz::Netz;
use ppc_admin::webauthn::Partei;
use ppc_db::migration;
use ppc_signer::protokoll as hmac_v1;
use ppc_uhr::{TestUhr, Uhr};
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use uuid::Uuid;

const RP: &str = "admin.ppcshop.at";
const ORIGIN: &str = "https://admin.ppcshop.at";
const BUERO: &str = "10.0.10.20";

struct Geteilt(Arc<TestUhr>);
impl Uhr for Geteilt {
    fn jetzt(&self) -> Timestamp {
        self.0.jetzt()
    }
}

enum Schluessel {
    Es(EcdsaKeyPair),
    Ed(Ed25519KeyPair),
}

/// Software Authenticator.
struct Authenticator {
    cred: Vec<u8>,
    k: Schluessel,
    zaehler: u32,
    synchron: bool,
}

impl Authenticator {
    fn es256(synchron: bool) -> Self {
        let rng = SystemRandom::new();
        let pkcs8 =
            EcdsaKeyPair::generate_pkcs8(&signature::ECDSA_P256_SHA256_ASN1_SIGNING, &rng).unwrap();
        let k =
            EcdsaKeyPair::from_pkcs8(&signature::ECDSA_P256_SHA256_ASN1_SIGNING, pkcs8.as_ref())
                .unwrap();
        Self {
            cred: Uuid::new_v4().as_bytes().repeat(2),
            k: Schluessel::Es(k),
            zaehler: 0,
            synchron,
        }
    }

    fn ed25519() -> Self {
        let k = Ed25519KeyPair::generate().unwrap();
        Self {
            cred: Uuid::new_v4().as_bytes().to_vec(),
            k: Schluessel::Ed(k),
            zaehler: 1,
            synchron: false,
        }
    }

    fn cose(&self) -> Vec<u8> {
        let z = Wert::Zahl;
        let w = match &self.k {
            Schluessel::Es(k) => {
                let p = k.public_key().as_ref();
                Wert::Tabelle(vec![
                    (z(1), z(2)),
                    (z(3), z(-7)),
                    (z(-1), z(1)),
                    (z(-2), Wert::Bytes(p[1..33].to_vec())),
                    (z(-3), Wert::Bytes(p[33..65].to_vec())),
                ])
            }
            Schluessel::Ed(k) => Wert::Tabelle(vec![
                (z(1), z(1)),
                (z(3), z(-8)),
                (z(-1), z(6)),
                (z(-2), Wert::Bytes(k.public_key().as_ref().to_vec())),
            ]),
        };
        schreiben::bytes(&w)
    }

    fn auth_daten(&self, at: bool) -> Vec<u8> {
        let mut d = Sha256::digest(RP).to_vec();
        let mut flags = 0x01 | 0x04;
        if self.synchron {
            flags |= 0x08 | 0x10;
        }
        if at {
            flags |= 0x40;
        }
        d.push(flags);
        d.extend(self.zaehler.to_be_bytes());
        if at {
            d.extend([0xaa; 16]);
            d.extend((self.cred.len() as u16).to_be_bytes());
            d.extend(&self.cred);
            d.extend(self.cose());
        }
        d
    }

    fn client_data(typ: &str, challenge: &str) -> Vec<u8> {
        json!({"type": typ, "challenge": challenge, "origin": ORIGIN, "crossOrigin": false})
            .to_string()
            .into_bytes()
    }

    /// Answer to `registrierung/start`.
    fn registrieren(&self, optionen: &Value, bezeichnung: &str) -> Value {
        let ch = optionen["publicKey"]["challenge"].as_str().unwrap();
        let att = Wert::Tabelle(vec![
            (Wert::Text("fmt".into()), Wert::Text("none".into())),
            (Wert::Text("attStmt".into()), Wert::Tabelle(vec![])),
            (
                Wert::Text("authData".into()),
                Wert::Bytes(self.auth_daten(true)),
            ),
        ]);
        json!({
            "challenge_id": optionen["challenge_id"],
            "client_data_json": b64::encode(&Self::client_data("webauthn.create", ch)),
            "attestation_object": b64::encode(&schreiben::bytes(&att)),
            "bezeichnung": bezeichnung,
        })
    }

    /// Answer to a challenge to log in or confirm.
    fn signieren(&mut self, optionen: &Value) -> Value {
        self.zaehler += 1;
        let ch = optionen["publicKey"]["challenge"].as_str().unwrap();
        let cd = Self::client_data("webauthn.get", ch);
        let ad = self.auth_daten(false);
        let mut m = ad.clone();
        m.extend(Sha256::digest(&cd));
        let sig = match &self.k {
            Schluessel::Es(k) => k.sign(&SystemRandom::new(), &m).unwrap().as_ref().to_vec(),
            Schluessel::Ed(k) => k.sign(&m).as_ref().to_vec(),
        };
        json!({
            "challenge_id": optionen["challenge_id"],
            "credential_id": b64::encode(&self.cred),
            "client_data_json": b64::encode(&cd),
            "authenticator_data": b64::encode(&ad),
            "signatur": b64::encode(&sig),
        })
    }
}

struct Umgebung {
    c: Client,
    d: Dienst,
    uhr: Arc<TestUhr>,
}

impl Umgebung {
    fn neu() -> Option<Self> {
        let Ok(url) = std::env::var("PPC_TEST_DATABASE_URL") else {
            assert!(
                std::env::var("PPC_DB_PFLICHT").is_err(),
                "PPC_DB_PFLICHT gesetzt, aber PPC_TEST_DATABASE_URL fehlt"
            );
            eprintln!("übersprungen: PPC_TEST_DATABASE_URL nicht gesetzt");
            return None;
        };
        let name = format!("ppc_test_{}", Uuid::new_v4().simple());
        let mut admin = Client::connect(&url, NoTls).unwrap();
        admin
            .batch_execute(&format!("CREATE DATABASE {name}"))
            .unwrap();
        let mut cfg: postgres::Config = url.parse().unwrap();
        cfg.dbname(&name);
        let mut c = cfg.connect(NoTls).unwrap();
        migration::migrieren(&mut c).unwrap();
        // The service runs as ppc_core: the test also checks the rights.
        c.batch_execute("SET ROLE ppc_core").unwrap();
        let uhr = Arc::new(TestUhr::neu("2027-03-01T08:00:00Z".parse().unwrap()));
        let e = Einstellung {
            partei: Partei {
                rp_id: RP.into(),
                origins: vec![ORIGIN.into()],
            },
            netze: Netz::liste("10.0.10.0/24").unwrap(),
            maschinen: vec![Maschine {
                id: "admin-mcp".into(),
                geheimnis: vec![7; 32],
            }],
        };
        let d = Dienst::neu(e, Box::new(Geteilt(uhr.clone())));
        Some(Self { c, d, uhr })
    }

    fn rufen(
        &mut self,
        methode: &str,
        pfad: &str,
        koepfe: &[(&str, &str)],
        koerper: &Value,
    ) -> Antwort {
        let k = if koerper.is_null() {
            Vec::new()
        } else {
            koerper.to_string().into_bytes()
        };
        self.roh(methode, pfad, koepfe, &k, BUERO)
    }

    fn roh(
        &mut self,
        methode: &str,
        pfad: &str,
        koepfe: &[(&str, &str)],
        k: &[u8],
        von: &str,
    ) -> Antwort {
        let koepfe: Vec<(String, String)> = koepfe
            .iter()
            .map(|(a, b)| (a.to_string(), b.to_string()))
            .collect();
        let adresse: IpAddr = von.parse().unwrap();
        self.d.bearbeiten(
            &mut self.c,
            &Anfrage {
                methode,
                pfad,
                koepfe: &koepfe,
                koerper: k,
                adresse,
            },
        )
    }

    fn mit(&mut self, token: &str, methode: &str, pfad: &str, koerper: &Value) -> Antwort {
        let h = format!("Bearer {token}");
        self.rufen(methode, pfad, &[("Authorization", &h)], koerper)
    }

    fn anmelden(&mut self, konto: &str, a: &mut Authenticator) -> String {
        let o = self
            .rufen("POST", "/v1/anmeldung/start", &[], &json!({"konto": konto}))
            .json();
        let r = self.rufen("POST", "/v1/anmeldung/abschluss", &[], &a.signieren(&o));
        assert_eq!(r.status, 200, "{}", r.koerper);
        r.json()["token"].as_str().unwrap().to_string()
    }

    fn registrieren(&mut self, code: &str, a: &Authenticator, name: &str) -> Antwort {
        let o = self.rufen(
            "POST",
            "/v1/passkey/registrierung/start",
            &[],
            &json!({"einrichtungscode": code}),
        );
        if o.status != 200 {
            return o;
        }
        let o = o.json();
        self.rufen(
            "POST",
            "/v1/passkey/registrierung/abschluss",
            &[],
            &a.registrieren(&o, name),
        )
    }

    fn freigabe(&mut self, token: &str, a: &mut Authenticator) {
        let o = self
            .mit(
                token,
                "POST",
                "/v1/bestaetigung/start",
                &json!({"art": "freigabesitzung"}),
            )
            .json();
        let r = self.mit(
            token,
            "POST",
            "/v1/bestaetigung/abschluss",
            &a.signieren(&o),
        );
        assert_eq!(r.status, 200, "{}", r.koerper);
    }

    fn vor(&self, d: SignedDuration) {
        self.uhr.vorstellen(d).unwrap();
    }

    fn eine<T: postgres::types::FromSqlOwned>(&mut self, sql: &str) -> T {
        self.c.query_one(sql, &[]).unwrap().get(0)
    }
}

macro_rules! umgebung {
    () => {
        match Umgebung::neu() {
            Some(u) => u,
            None => return,
        }
    };
}

#[test]
fn adm01_anmeldung_stufen_ablehnung() {
    let mut u = umgebung!();
    let jetzt = u.uhr.jetzt();

    // --- Erstzugang über die Konsole
    let code = dienst::einrichten(&mut u.c, "wolfgang", "Wolfgang Preier", jetzt).unwrap();
    let mut hw = Authenticator::es256(false);
    // Only from the office network (O-30)
    let r = u.roh("GET", "/v1/gesund", &[], b"", "8.8.8.8");
    assert_eq!(r.status, 403);
    assert_eq!(u.rufen("GET", "/v1/gesund", &[], &Value::Null).status, 200);
    let r = u.registrieren(&code, &hw, "YubiKey 5 NFC");
    assert_eq!(r.status, 201, "{}", r.koerper);
    assert_eq!(r.json()["hardware"], true);
    // Code only once; console refuses further first access.
    assert_eq!(u.registrieren(&code, &hw, "nochmal").status, 401);
    assert!(dienst::einrichten(&mut u.c, "mallory", "M", jetzt).is_err());
    assert_eq!(
        u.eine::<String>(
            "SELECT bestaetigung FROM journal.admin_aktion WHERE aktion = 'admin.einrichten'"
        ),
        "server_konsole"
    );
    assert_eq!(
        u.eine::<i64>(
            "SELECT count(*) FROM journal.ereignis WHERE event_type = 'ADMIN_PASSKEY_REGISTRIERT'"
        ),
        1
    );

    // --- Anmeldung
    let token = u.anmelden("wolfgang", &mut hw);
    let ich = u.mit(&token, "GET", "/v1/ich", &Value::Null);
    assert_eq!(ich.status, 200);
    assert_eq!(ich.json()["hoechste_stufe"], 4);
    assert_eq!(u.rufen("GET", "/v1/ich", &[], &Value::Null).status, 401);
    assert_eq!(u.mit("AAAA", "GET", "/v1/ich", &Value::Null).status, 401);

    // Wrong signature, repetition, foreign key: rejected and logged.
    let o = u
        .rufen(
            "POST",
            "/v1/anmeldung/start",
            &[],
            &json!({"konto": "wolfgang"}),
        )
        .json();
    let mut x = hw.signieren(&o);
    x["signatur"] = json!(b64::encode(&[
        0x30, 0x06, 0x02, 0x01, 0x01, 0x02, 0x01, 0x01
    ]));
    assert_eq!(
        u.rufen("POST", "/v1/anmeldung/abschluss", &[], &x).status,
        401
    );
    let gut = hw.signieren(&o);
    assert_eq!(
        u.rufen("POST", "/v1/anmeldung/abschluss", &[], &gut).status,
        401,
        "Challenge schon verbraucht"
    );
    let mut fremd = Authenticator::es256(false);
    let o = u
        .rufen(
            "POST",
            "/v1/anmeldung/start",
            &[],
            &json!({"konto": "wolfgang"}),
        )
        .json();
    assert_eq!(
        u.rufen("POST", "/v1/anmeldung/abschluss", &[], &fremd.signieren(&o))
            .status,
        401
    );
    assert_eq!(
        u.eine::<i64>("SELECT count(*) FROM admin.anmeldung WHERE ergebnis = 'abgelehnt' AND konto_id = 'wolfgang'"),
        2
    );
    // Counter: old assertion with smaller counter (cloned key).
    let o = u
        .rufen(
            "POST",
            "/v1/anmeldung/start",
            &[],
            &json!({"konto": "wolfgang"}),
        )
        .json();
    let gespeichert: i64 = u.eine("SELECT zaehler FROM admin.passkey");
    hw.zaehler = u32::try_from(gespeichert).unwrap() - 1; // signieren zählt +1 → gleich, nicht gestiegen
    let alt = hw.signieren(&o);
    assert_eq!(
        u.rufen("POST", "/v1/anmeldung/abschluss", &[], &alt).status,
        401
    );
    hw.zaehler = 10;
    assert_eq!(u.mit(&token, "GET", "/v1/ich", &Value::Null).status, 401);
    u.vor(SignedDuration::from_mins(10));
    let token = u.anmelden("wolfgang", &mut hw);

    // --- Maschine (Protokoll v1): nur Stufe 1
    let zeit = u.uhr.jetzt().as_second();
    let nonce = "ab".repeat(16);
    let zeile = hmac_v1::signierzeile_fuer(
        PROTOKOLL_ADMIN,
        "GET",
        "/v1/konten",
        "admin-mcp",
        zeit,
        &nonce,
        b"",
    );
    let sig = hmac_v1::hmac_hex(&[7; 32], &zeile);
    let zeit_s = zeit.to_string();
    let koepfe = [
        ("PPC-Client", "admin-mcp"),
        ("PPC-Zeit", zeit_s.as_str()),
        ("PPC-Nonce", nonce.as_str()),
        ("PPC-Signatur", sig.as_str()),
    ];
    let r = u.rufen("GET", "/v1/konten", &koepfe, &Value::Null);
    assert_eq!(r.status, 200, "{}", r.koerper);
    assert_eq!(
        u.rufen("GET", "/v1/konten", &koepfe, &Value::Null).status,
        401,
        "Nonce nur einmal"
    );
    let k = json!({"name": "X", "grund": "Test"});
    let zeile = hmac_v1::signierzeile_fuer(
        PROTOKOLL_ADMIN,
        "POST",
        "/v1/konten/wolfgang/name",
        "admin-mcp",
        zeit,
        &"cd".repeat(16),
        k.to_string().as_bytes(),
    );
    let sig = hmac_v1::hmac_hex(&[7; 32], &zeile);
    let n2 = "cd".repeat(16);
    let koepfe = [
        ("PPC-Client", "admin-mcp"),
        ("PPC-Zeit", zeit_s.as_str()),
        ("PPC-Nonce", n2.as_str()),
        ("PPC-Signatur", sig.as_str()),
    ];
    assert_eq!(
        u.rufen("POST", "/v1/konten/wolfgang/name", &koepfe, &k)
            .status,
        403
    );

    // --- Stufe 2: ohne Bestätigung, ADMIN_AKTION mit IT-Ticket
    let r = u.mit(
        &token,
        "POST",
        "/v1/konten/wolfgang/name",
        &json!({"name": "Wolfgang P.", "grund": "Anzeigename", "it_ticket_id": "IT-4711"}),
    );
    assert_eq!(r.status, 200, "{}", r.koerper);
    let z = u.c.query_one(
        "SELECT stufe, bestaetigung, it_ticket_id, admin FROM journal.admin_aktion WHERE aktion = 'admin.konto_name'", &[]).unwrap();
    assert_eq!(
        (
            z.get::<_, i16>(0),
            z.get::<_, String>(1),
            z.get::<_, String>(2),
            z.get::<_, String>(3)
        ),
        (2, "keine".into(), "IT-4711".into(), "wolfgang".into())
    );
    // rejected without reason
    assert_eq!(
        u.mit(
            &token,
            "POST",
            "/v1/konten/wolfgang/name",
            &json!({"name": "Y", "grund": " "})
        )
        .status,
        400
    );

    // --- Stufe 4: Vorgang neues Konto „technik“ (Stufe 2)
    assert_eq!(u.mit(&token, "POST", "/v1/vorgaenge",
        &json!({"aktion": "admin.konto_anlegen", "inhalt": {"konto": "technik", "name": "Technik", "hoechste_stufe": 2}, "grund": "neuer Zugang"})).status,
        403, "ohne Freigabesitzung");
    u.freigabe(&token, &mut hw);
    let v = u.mit(&token, "POST", "/v1/vorgaenge",
        &json!({"aktion": "admin.konto_anlegen", "inhalt": {"konto": "technik", "name": "Technik", "hoechste_stufe": 2}, "grund": "neuer Zugang", "it_ticket_id": "IT-4712"}));
    assert_eq!(v.status, 201, "{}", v.koerper);
    let v = v.json();
    let vid = v["id"].as_str().unwrap().to_string();
    let anzeige = v["anzeige"].as_str().unwrap().to_string();
    // Display on the second device: shows the specified content
    let a = u.rufen("GET", &anzeige, &[], &Value::Null);
    assert_eq!(a.status, 200, "{}", a.koerper);
    let a = a.json();
    assert_eq!(a["vorgang"]["inhalt"]["konto"], "technik");
    assert_eq!(
        u.rufen(
            "GET",
            &format!("/v1/vorgang/{vid}/anzeige?k=falsch"),
            &[],
            &Value::Null
        )
        .status,
        404
    );
    let kk = anzeige.split("k=").nth(1).unwrap().to_string();
    // Execute before confirmation does not go
    assert_eq!(
        u.mit(
            &token,
            "POST",
            &format!("/v1/vorgaenge/{vid}/ausfuehren"),
            &Value::Null
        )
        .status,
        409
    );
    let mut b = hw.signieren(&a);
    b["k"] = json!(kk);
    let r = u.rufen("POST", &format!("/v1/vorgang/{vid}/bestaetigen"), &[], &b);
    assert_eq!(r.status, 200, "{}", r.koerper);
    // Withdrawal period 24 h
    assert_eq!(
        u.mit(
            &token,
            "POST",
            &format!("/v1/vorgaenge/{vid}/ausfuehren"),
            &Value::Null
        )
        .status,
        409
    );
    u.vor(SignedDuration::from_hours(24));
    // Session finished after idle, exit is saved
    assert_eq!(u.mit(&token, "GET", "/v1/ich", &Value::Null).status, 401);
    assert_eq!(
        u.eine::<String>("SELECT beendet_grund FROM admin.sitzung ORDER BY angelegt DESC LIMIT 1"),
        "ablauf"
    );
    let token = u.anmelden("wolfgang", &mut hw);
    assert_eq!(
        u.mit(
            &token,
            "POST",
            &format!("/v1/vorgaenge/{vid}/ausfuehren"),
            &Value::Null
        )
        .status,
        403,
        "Freigabe fehlt"
    );
    u.freigabe(&token, &mut hw);
    let r = u.mit(
        &token,
        "POST",
        &format!("/v1/vorgaenge/{vid}/ausfuehren"),
        &Value::Null,
    );
    assert_eq!(r.status, 200, "{}", r.koerper);
    let code_t = r.json()["einrichtungscode"].as_str().unwrap().to_string();
    let z = u.c.query_one(
        "SELECT stufe, bestaetigung, it_ticket_id FROM journal.admin_aktion WHERE aktion = 'admin.konto_anlegen'", &[]).unwrap();
    assert_eq!(
        (
            z.get::<_, i16>(0),
            z.get::<_, String>(1),
            z.get::<_, String>(2)
        ),
        (4, "transaktionsbestaetigung".into(), "IT-4712".into())
    );
    assert_eq!(u.eine::<i64>("SELECT count(*) FROM admin.mitteilung"), 2);
    assert_eq!(
        u.mit(
            &token,
            "POST",
            &format!("/v1/vorgaenge/{vid}/ausfuehren"),
            &Value::Null
        )
        .status,
        409,
        "nur einmal"
    );

    // technic registers a synchronized passkey (no hardware key)
    let mut sync = Authenticator::es256(true);
    let r = u.registrieren(&code_t, &sync, "Windows Hello");
    assert_eq!(r.status, 201, "{}", r.koerper);
    assert_eq!(r.json()["hardware"], false);
    let t_token = u.anmelden("technik", &mut sync);
    // Level 3 above the account level
    assert_eq!(
        u.mit(
            &t_token,
            "POST",
            "/v1/konten/wolfgang/sperren",
            &json!({"grund": "x"})
        )
        .status,
        403
    );
    assert_eq!(
        u.mit(
            &t_token,
            "POST",
            "/v1/bestaetigung/start",
            &json!({"art": "freigabesitzung"})
        )
        .status,
        403
    );

    // --- Stufe 3 einzeln bestätigt: Passkey von technik widerrufen
    let cid = b64::encode(&sync.cred);
    let pfad = format!("/v1/passkeys/{cid}/widerrufen");
    // Release session still running (15 min) → first run
    u.vor(SignedDuration::from_mins(16));
    let token = u.anmelden("wolfgang", &mut hw);
    let koerper = json!({"grund": "Gerät verloren", "it_ticket_id": "IT-4713"});
    assert_eq!(
        u.mit(&token, "POST", &pfad, &koerper).status,
        403,
        "Stufe 3 ohne Bestätigung"
    );
    let o = u
        .mit(
            &token,
            "POST",
            "/v1/bestaetigung/start",
            &json!({"art": "aktion", "pfad": pfad, "koerper": koerper}),
        )
        .json();
    let r = u.mit(
        &token,
        "POST",
        "/v1/bestaetigung/abschluss",
        &hw.signieren(&o),
    );
    assert_eq!(r.status, 200, "{}", r.koerper);
    let bid = r.json()["bestaetigung_id"].as_str().unwrap().to_string();
    let auth = format!("Bearer {token}");
    let h = [
        ("Authorization", auth.as_str()),
        ("PPC-Bestaetigung", bid.as_str()),
    ];
    // other body: confirmation is not valid
    assert_eq!(
        u.rufen("POST", &pfad, &h, &json!({"grund": "anders"}))
            .status,
        403
    );
    let r = u.rufen("POST", &pfad, &h, &koerper);
    assert_eq!(r.status, 200, "{}", r.koerper);
    assert_eq!(
        u.rufen("POST", &pfad, &h, &koerper).status,
        403,
        "Bestätigung nur einmal"
    );
    assert_eq!(
        u.eine::<String>("SELECT bestaetigung FROM journal.admin_aktion WHERE aktion = 'admin.passkey_widerrufen'"),
        "passkey"
    );
    // Session of technology with the revoked passkey is finished
    assert_eq!(u.mit(&t_token, "GET", "/v1/ich", &Value::Null).status, 401);

    // --- Synchronisierter Schlüssel kann Stufe 4 nicht bestätigen
    u.freigabe(&token, &mut hw);
    let v = u.mit(&token, "POST", "/v1/vorgaenge",
        &json!({"aktion": "admin.passkey_hinzufuegen", "inhalt": {"konto": "wolfgang", "hardware": true}, "grund": "Ersatzschlüssel"})).json();
    let anzeige = v["anzeige"].as_str().unwrap().to_string();
    let vid2 = v["id"].as_str().unwrap().to_string();
    // Ed25519 key we do not register: unknown key is rejected
    let mut fremd_ed = Authenticator::ed25519();
    let a = u.rufen("GET", &anzeige, &[], &Value::Null).json();
    let mut b = fremd_ed.signieren(&a);
    b["k"] = json!(anzeige.split("k=").nth(1).unwrap());
    assert_eq!(
        u.rufen("POST", &format!("/v1/vorgang/{vid2}/bestaetigen"), &[], &b)
            .status,
        401
    );
    // Cancel (Level 2)
    let r = u.mit(
        &token,
        "POST",
        &format!("/v1/vorgaenge/{vid2}/abbrechen"),
        &json!({"grund": "doch nicht"}),
    );
    assert_eq!(r.status, 200, "{}", r.koerper);
    assert_eq!(u.rufen("GET", &anzeige, &[], &Value::Null).status, 409);

    // --- Sperren (Stufe 3 in der Freigabesitzung) beendet Sitzungen
    let r = u.mit(
        &token,
        "POST",
        "/v1/konten/technik/sperren",
        &json!({"grund": "Test"}),
    );
    assert_eq!(r.status, 200, "{}", r.koerper);
    assert_eq!(
        u.eine::<String>(
            "SELECT bestaetigung FROM journal.admin_aktion WHERE aktion = 'admin.konto_sperren'"
        ),
        "freigabesitzung"
    );

    // --- Leerlauf 30 min
    u.vor(SignedDuration::from_mins(31));
    assert_eq!(u.mit(&token, "GET", "/v1/ich", &Value::Null).status, 401);

    // --- Co-author: OpenAI Codex. Three failed assertions trigger a ten-minute lock.
    for _ in 0..3 {
        let o = u
            .rufen(
                "POST",
                "/v1/anmeldung/start",
                &[],
                &json!({"konto": "wolfgang"}),
            )
            .json();
        let mut x = hw.signieren(&o);
        x["signatur"] = json!("AAAA");
        assert_eq!(
            u.rufen("POST", "/v1/anmeldung/abschluss", &[], &x).status,
            401
        );
    }
    assert_eq!(
        u.rufen(
            "POST",
            "/v1/anmeldung/start",
            &[],
            &json!({"konto": "wolfgang"})
        )
        .status,
        429
    );
    u.vor(SignedDuration::from_mins(10));
    let _ = u.anmelden("wolfgang", &mut hw);

    // --- Protokolle sind unveränderlich, Rückbau verweigert
    assert!(u.c.batch_execute("DELETE FROM admin.anmeldung").is_err());
    assert!(u.c.batch_execute("DELETE FROM admin.konto").is_err());
    u.c.batch_execute("RESET ROLE").unwrap();
    assert_eq!(migration::zuruecknehmen(&mut u.c).unwrap(), 25);
    assert_eq!(migration::zuruecknehmen(&mut u.c).unwrap(), 24);
    assert_eq!(migration::zuruecknehmen(&mut u.c).unwrap(), 23);
    assert_eq!(migration::zuruecknehmen(&mut u.c).unwrap(), 22);
    assert_eq!(migration::zuruecknehmen(&mut u.c).unwrap(), 21);
    assert_eq!(migration::zuruecknehmen(&mut u.c).unwrap(), 20);
    assert_eq!(migration::zuruecknehmen(&mut u.c).unwrap(), 19);
    assert_eq!(migration::zuruecknehmen(&mut u.c).unwrap(), 18);
    assert_eq!(migration::zuruecknehmen(&mut u.c).unwrap(), 17);
    assert_eq!(migration::zuruecknehmen(&mut u.c).unwrap(), 16);
    assert_eq!(migration::zuruecknehmen(&mut u.c).unwrap(), 15);
    assert_eq!(migration::zuruecknehmen(&mut u.c).unwrap(), 14);
    assert_eq!(migration::zuruecknehmen(&mut u.c).unwrap(), 13);
    assert_eq!(migration::zuruecknehmen(&mut u.c).unwrap(), 12);
    assert!(migration::zuruecknehmen(&mut u.c).is_err());
    // Journal chain remains valid
    let n: i64 = u.eine("SELECT count(*) FROM journal.admin_aktion");
    assert_eq!(n, 6);
}

#[test]
fn ppc_verify_sieht_keine_token() {
    let mut u = umgebung!();
    u.c.batch_execute("RESET ROLE; SET ROLE ppc_verify")
        .unwrap();
    assert!(u.c.batch_execute("SELECT * FROM admin.sitzung").is_err());
    u.c.batch_execute("RESET ROLE; SET ROLE ppc_verify")
        .unwrap();
    assert!(
        u.c.batch_execute("SELECT * FROM admin.einrichtung")
            .is_err()
    );
    u.c.batch_execute("RESET ROLE; SET ROLE ppc_verify")
        .unwrap();
    u.c.batch_execute("SELECT * FROM admin.konto, admin.passkey, admin.anmeldung")
        .unwrap();
}

#[test]
fn three_failures_ten_minutes_ten_cycles() {
    let mut u = umgebung!();
    let now = u.uhr.jetzt();
    let code = dienst::einrichten(&mut u.c, "probe", "Test", now).unwrap();
    let mut key = Authenticator::es256(false);
    assert_eq!(u.registrieren(&code, &key, "Test").status, 201);
    for cycle in 1..=10 {
        for _ in 0..3 {
            let options = u.rufen(
                "POST",
                "/v1/anmeldung/start",
                &[],
                &json!({"konto":"probe"}),
            );
            assert_eq!(options.status, 200);
            let mut assertion = key.signieren(&options.json());
            assertion["signatur"] = json!("AAAA");
            assert_eq!(
                u.rufen("POST", "/v1/anmeldung/abschluss", &[], &assertion)
                    .status,
                401
            );
        }
        u.vor(SignedDuration::from_secs(599));
        assert_eq!(
            u.rufen(
                "POST",
                "/v1/anmeldung/start",
                &[],
                &json!({"konto":"probe"})
            )
            .status,
            429
        );
        u.vor(SignedDuration::from_secs(1));
        assert_eq!(
            u.eine::<bool>("SELECT gesperrt FROM admin.konto"),
            cycle == 10
        );
    }
    u.c.batch_execute("RESET ROLE").unwrap();
    assert_eq!(
        u.eine::<i64>(
            "SELECT count(*) FROM admin.alert WHERE mail_sent IS NULL AND ticket_sent IS NULL"
        ),
        1
    );
}

// JOB-02: releasing a failed job requires an authenticated operator and a journal entry.
#[test]
fn job_release_is_audited_once() {
    let mut u = umgebung!();
    let now = u.uhr.jetzt();
    let code = dienst::einrichten(&mut u.c, "probe", "Test", now).unwrap();
    let mut key = Authenticator::es256(false);
    assert_eq!(u.registrieren(&code, &key, "Test").status, 201);
    let token = u.anmelden("probe", &mut key);
    let event: uuid::Uuid = u.eine("SELECT event_id FROM journal.admin_aktion");
    let mut tx = u.c.transaction().unwrap();
    let id = ppc_db::outbox::enqueue(&mut tx, event, "test.work", 1).unwrap();
    tx.commit().unwrap();
    let claim = ppc_db::outbox::claim(&mut u.c, "test.work")
        .unwrap()
        .unwrap();
    assert!(ppc_db::outbox::finish(&mut u.c, &claim, ppc_db::outbox::Outcome::Permanent).unwrap());
    let path = "/v1/jobs/retry";
    let request = json!({"id":id,"generation":0,"reason":"Corrected"});
    assert_eq!(u.rufen("POST", path, &[], &request).status, 401);
    assert_eq!(
        u.mit(
            &token,
            "POST",
            path,
            &json!({"id":id,"generation":0,"reason":"  "})
        )
        .status,
        400
    );
    let list = u.mit(&token, "GET", "/v1/jobs?state=failed", &Value::Null);
    assert_eq!(list.json()["jobs"][0]["id"], json!(id));
    assert_eq!(u.mit(&token, "POST", path, &request).status, 200);
    assert_eq!(u.mit(&token, "POST", path, &request).status, 409);
    assert_eq!(u.eine::<i64>("SELECT count(*) FROM journal.admin_aktion WHERE aktion='admin.job_retry' AND grund='Corrected'"),1);
}

/// Open points with their ticket, for the warning in the admin page (A-AUF-04).
#[test]
fn offene_punkte_mit_ticket() {
    let mut u = umgebung!();
    let now = u.uhr.jetzt();
    let code = dienst::einrichten(&mut u.c, "probe", "Test", now).unwrap();
    let mut key = Authenticator::es256(false);
    assert_eq!(u.registrieren(&code, &key, "Test").status, 201);
    let token = u.anmelden("probe", &mut key);
    let path = "/v1/offene-punkte";
    assert_eq!(u.rufen("GET", path, &[], &Value::Null).status, 401);
    assert_eq!(
        u.mit(&token, "GET", path, &Value::Null).json(),
        json!({"punkte": []})
    );
    let mut tx = u.c.transaction().unwrap();
    ppc_aufgabe::melden(
        &mut tx,
        &ppc_aufgabe::Meldung {
            typ: ppc_aufgabe::Typ::Mindestaufschlag,
            bezug: "KUNDE:k-10001:ARTIKEL:A-000001".into(),
            satz: "Preis zu niedrig".into(),
            frist: None,
            prioritaet: ppc_aufgabe::Prioritaet::Dringend,
            daten: json!({}),
        },
        now,
        now.to_zoned_datetime(jiff::tz::TimeZone::UTC).date(),
    )
    .unwrap();
    tx.commit().unwrap();
    let j = u.mit(&token, "GET", path, &Value::Null).json();
    let p = &j["punkte"][0];
    assert_eq!(p["typ"], "mindestaufschlag");
    assert_eq!(p["prioritaet"], "dringend");
    assert_eq!(p["satz"], "Preis zu niedrig");
    assert_eq!(p["ticket"], Value::Null);
}

// Co-author: OpenAI Codex. Simulate time passing without a live browser.
#[test]
fn remembered_session_still_expires() {
    let mut u = umgebung!();
    let now = u.uhr.jetzt();
    let code = dienst::einrichten(&mut u.c, "probe", "Test", now).unwrap();
    let mut key = Authenticator::es256(false);
    assert_eq!(u.registrieren(&code, &key, "Test").status, 201);
    let token = u.anmelden("probe", &mut key);
    u.c.execute("UPDATE admin.sitzung SET remembered=true", &[])
        .unwrap();
    u.vor(SignedDuration::from_mins(31));
    assert_eq!(u.mit(&token, "GET", "/v1/ich", &Value::Null).status, 200);
    u.vor(SignedDuration::from_mins(120));
    assert_eq!(u.mit(&token, "GET", "/v1/ich", &Value::Null).status, 401);
    let token = u.anmelden("probe", &mut key);
    u.c.execute("UPDATE admin.sitzung SET remembered=true", &[])
        .unwrap();
    for _ in 1..12 {
        u.vor(SignedDuration::from_hours(1));
        assert_eq!(u.mit(&token, "GET", "/v1/ich", &Value::Null).status, 200);
    }
    u.vor(SignedDuration::from_hours(1));
    assert_eq!(u.mit(&token, "GET", "/v1/ich", &Value::Null).status, 401);
}
