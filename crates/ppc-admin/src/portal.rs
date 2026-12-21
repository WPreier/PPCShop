//! Co-author: OpenAI Codex. ShopLab customer origin, separate process and DB role.
use aws_lc_rs::rand::{SecureRandom, SystemRandom};
use postgres::{Client, NoTls};
use ppc_admin::{
    b64,
    webauthn::{self, Partei},
};
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use std::{
    collections::HashMap,
    env,
    io::Read,
    process::ExitCode,
    time::{Duration, Instant},
};
use tiny_http::{Header, Request, Response};

// SeDat streams decoded HTTP bodies with no Content-Length. Reject oversized
// payloads even when a valid JSON prefix is followed only by whitespace.
const MAX_BODY: usize = 32768;
fn read_body(reader: impl Read) -> Option<Value> {
    let mut buf = Vec::new();
    reader
        .take((MAX_BODY + 1) as u64)
        .read_to_end(&mut buf)
        .ok()?;
    if buf.len() > MAX_BODY {
        return None;
    }
    serde_json::from_slice(&buf).ok()
}
#[test]
fn streamed_request_limit() {
    let mut buf = b"{}".to_vec();
    buf.resize(MAX_BODY, b' ');
    assert_eq!(read_body(buf.as_slice()), Some(json!({})));
    buf.push(b' ');
    assert_eq!(read_body(buf.as_slice()), None);
    assert_eq!(read_body(&b"{}{}"[..]), None);
}

const COOKIE: &str = "__Host-ppc-customer=";
type Reply = (Value, Option<String>);
struct Pending {
    start: Instant,
    origin: String,
    invite: Option<Vec<u8>>,
}
#[derive(Default)]
struct Portal {
    pending: HashMap<String, Pending>,
}
fn fresh() -> Option<Vec<u8>> {
    let mut value = vec![0; 32];
    SystemRandom::new().fill(&mut value).ok()?;
    Some(value)
}
fn digest(value: &str) -> Vec<u8> {
    Sha256::digest(value.as_bytes()).to_vec()
}
fn header<'a>(r: &'a Request, name: &'static str) -> Option<&'a str> {
    let mut values = r.headers().iter().filter(|h| h.field.equiv(name));
    let first = values.next()?;
    values.next().is_none().then(|| first.value.as_str())
}
fn database() -> Option<Client> {
    let mut cfg = env::var("PPC_DATABASE_URL")
        .ok()?
        .parse::<postgres::Config>()
        .ok()?;
    if cfg.get_user() != Some("ppc_portal") {
        return None;
    }
    cfg.connect_timeout(Duration::from_secs(2))
        .options("-c statement_timeout=2500 -c lock_timeout=1500")
        .connect(NoTls)
        .ok()
}
impl Portal {
    fn handle(&mut self, req: &mut Request) -> Option<Reply> {
        if req.method() != &tiny_http::Method::Post
            || header(req, "Content-Type")? != "application/json"
            || req.body_length().is_some_and(|n| n > MAX_BODY)
        {
            return None;
        }
        let origin = header(req, "Origin")?.to_owned();
        if !matches!(
            origin.as_str(),
            "https://shoplab.ppc.at" | "https://shoplab.ppc.at:18443"
        ) {
            return None;
        }
        let party = Partei {
            rp_id: "shoplab.ppc.at".into(),
            origins: vec![origin.clone()],
        };
        let body = read_body(req.as_reader())?;
        let bytes = |field: &str| b64::decode(body[field].as_str()?);
        self.pending
            .retain(|_, v| v.start.elapsed() < Duration::from_secs(120));
        match req.url() {
            "/account" | "/quote" | "/place" => {
                let token = header(req, "Cookie")?
                    .split(';')
                    .find_map(|s| s.trim().strip_prefix(COOKIE))?;
                if token.len() != 43 || !body.is_object() {
                    return None;
                }
                let op = req.url().strip_prefix('/')?;
                let row = database()?
                    .query_one(
                        "SELECT portal.checkout($1,$2,$3,$4)",
                        &[&digest(token), &origin, &op, &body],
                    )
                    .ok()?;
                Some((row.get::<_, Option<Value>>(0)?, None))
            }
            "/me" | "/logout" => {
                let token = header(req, "Cookie")
                    .unwrap_or("")
                    .split(';')
                    .find_map(|s| s.trim().strip_prefix(COOKIE))
                    .unwrap_or("");
                let logout = req.url() == "/logout";
                let mut person = None;
                if token.len() == 43 {
                    let mut db = database()?;
                    if logout {
                        db.execute("UPDATE portal.contact SET session_hash=NULL,until_at=NULL WHERE session_hash=$1 AND origin=$2",&[&digest(token),&origin]).ok()?;
                    } else {
                        person=db.query_opt("SELECT display_name,customer FROM portal.contact WHERE active AND session_hash=$1 AND origin=$2 AND until_at>clock_timestamp()",&[&digest(token),&origin]).ok()?.map(|r|json!({"name":r.get::<_,String>(0),"customer":r.get::<_,String>(1)}));
                    }
                }
                Some((
                    json!({"person":person}),
                    logout.then(|| "Clear; Max-Age=0".to_owned()),
                ))
            }
            "/register/start" | "/login/start" => {
                if self.pending.len() >= 1024 {
                    return None;
                }
                let mut invite = None;
                let mut handle = None;
                if req.url() == "/register/start" {
                    let hash = digest(body["code"].as_str()?);
                    let row=database()?.query_opt("SELECT handle FROM portal.contact WHERE active AND invite=$1 AND expires>clock_timestamp() AND credential IS NULL",&[&hash]).ok()??;
                    handle = Some(b64::encode(&row.get::<_, Vec<u8>>(0)));
                    invite = Some(hash);
                }
                let challenge = b64::encode(&fresh()?);
                self.pending.insert(
                    challenge.clone(),
                    Pending {
                        start: Instant::now(),
                        origin,
                        invite,
                    },
                );
                Some((json!({"challenge":challenge,"handle":handle}), None))
            }
            "/register/finish" | "/login/finish" => {
                let pending = self.pending.remove(body["challenge"].as_str()?)?;
                if pending.origin != origin {
                    return None;
                }
                let ch = bytes("challenge")?;
                let client = bytes("client")?;
                if let Some(hash) = pending.invite {
                    if req.url() != "/register/finish" {
                        return None;
                    }
                    let res = webauthn::registrierung_pruefen(
                        &client,
                        &bytes("attestation")?,
                        &ch,
                        &party,
                    )
                    .ok()?;
                    let key = res.schluessel;
                    if database()?.execute("UPDATE portal.contact SET invite=NULL,expires=NULL,credential=$2,cose=$3,counter=$4 WHERE active AND invite=$1 AND expires>clock_timestamp() AND credential IS NULL",&[&hash,&key.credential_id,&key.cose,&i64::from(res.zaehler)]).ok()?!=1{return None}
                    return Some((json!({"registered":true}), None));
                }
                if req.url() != "/login/finish" {
                    return None;
                }
                let mut db = database()?;
                let mut tx = db.transaction().ok()?;
                let handle = bytes("handle")?;
                let row=tx.query_opt("SELECT cose,counter FROM portal.contact WHERE active AND credential=$1 AND handle=$2 FOR UPDATE",&[&bytes("id")?,&handle]).ok()??;
                let auth = webauthn::assertion_pruefen(
                    &client,
                    &bytes("auth")?,
                    &bytes("signature")?,
                    &ch,
                    &row.get::<_, Vec<u8>>(0),
                    row.get(1),
                    &party,
                )
                .ok()?;
                let token = b64::encode(&fresh()?);
                tx.execute("UPDATE portal.contact SET session_hash=$1,until_at=clock_timestamp()+interval '2 hours',origin=$2,counter=$3 WHERE handle=$4",&[&digest(&token),&origin,&i64::from(auth.zaehler),&handle]).ok()?;
                tx.commit().ok()?;
                Some((json!({"ok":true}), Some(token)))
            }
            _ => None,
        }
    }
}
pub fn run() -> ExitCode {
    let port = env::var("SHOPLAB_PORTAL_PORT").unwrap_or_else(|_| "18096".into());
    if database().is_none() {
        return ExitCode::FAILURE;
    }
    let Ok(server) = tiny_http::Server::http(format!("127.0.0.1:{port}")) else {
        return ExitCode::FAILURE;
    };
    let mut state = Portal::default();
    for mut req in server.incoming_requests() {
        let (status, (body, cookie)) = state
            .handle(&mut req)
            .map_or((403, (json!({"ok":false}), None)), |r| (200, r));
        let mut resp = Response::from_string(body.to_string()).with_status_code(status);
        for (name, value) in [
            ("Content-Type", "application/json"),
            ("Cache-Control", "no-store"),
            ("X-Content-Type-Options", "nosniff"),
        ] {
            if let Ok(h) = Header::from_bytes(name, value) {
                resp.add_header(h)
            }
        }
        if let Some(value) = cookie
            && let Ok(h) = Header::from_bytes(
                "Set-Cookie",
                format!("{COOKIE}{value}; Path=/; Secure; HttpOnly; SameSite=Strict"),
            )
        {
            resp.add_header(h)
        }
        let _ = req.respond(resp);
    }
    ExitCode::FAILURE
}
