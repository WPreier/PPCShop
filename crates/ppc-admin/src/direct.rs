// Co-author: OpenAI Codex. ShopLab direct customer revisions, invitation only.
use super::*;
use serde::Serialize;

#[derive(Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
struct Contact {
    name: String,
    email: String,
}
#[derive(Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
struct Address {
    kind: String,
    street: String,
    zip: String,
    city: String,
    country: String,
}
#[derive(Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
struct Rate {
    sku: String,
    net: String,
}
#[derive(Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
struct Profile {
    name: String,
    uid: String,
    contacts: Vec<Contact>,
    addresses: Vec<Address>,
    terms: u16,
    discount: u16,
    early: u16,
    days: u16,
    limit: String,
    rates: Vec<Rate>,
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Edit {
    id: String,
    base: i32,
    reason: String,
    profile: Option<Profile>,
    contact: Option<usize>,
}
fn text(s: &str) -> bool {
    !s.is_empty() && s.trim() == s && s.len() <= 200 && !s.chars().any(char::is_control)
}
fn amount(s: &str) -> bool {
    (1..=12).contains(&s.len())
        && s.bytes().all(|c| c.is_ascii_digit())
        && (s == "0" || !s.starts_with('0'))
}
impl Profile {
    fn valid(&self) -> bool {
        let mut emails = std::collections::HashSet::new();
        let mut skus = std::collections::HashSet::new();
        text(&self.name)
            && (self.uid.is_empty() || text(&self.uid))
            && (1..=12).contains(&self.contacts.len())
            && self.contacts.iter().all(|c| {
                text(&c.name)
                    && text(&c.email)
                    && !c.email.contains(char::is_whitespace)
                    && c.email.split_once('@').is_some_and(|(user, domain)| {
                        !user.is_empty()
                            && !domain.contains('@')
                            && domain.len() > 8
                            && domain.to_lowercase().ends_with(".invalid")
                    })
                    && emails.insert(c.email.to_lowercase())
            })
            && (1..=12).contains(&self.addresses.len())
            && self.addresses.iter().any(|a| a.kind == "billing")
            && self.addresses.iter().all(|a| {
                matches!(a.kind.as_str(), "billing" | "shipping")
                    && text(&a.street)
                    && text(&a.zip)
                    && text(&a.city)
                    && a.country.len() == 2
                    && a.country.bytes().all(|b| b.is_ascii_uppercase())
            })
            && self.terms <= 365
            && self.discount <= 10000
            && self.early <= 10000
            && self.days <= self.terms
            && (self.early == 0) == (self.days == 0)
            && amount(&self.limit)
            && self.rates.len() <= 50
            && self.rates.iter().all(|r| {
                ppc_katalog::artikel::artikelnummer_gueltig(&r.sku)
                    && skus.insert(&r.sku)
                    && amount(&r.net)
                    && r.net != "0"
            })
    }
}
impl Dienst {
    pub(super) fn direct(
        &self,
        tx: &mut Transaction<'_>,
        wer: &Wer,
        a: &Anfrage,
        now: Timestamp,
        op: &str,
    ) -> Erg {
        self.stufe(tx, wer, Stufe::Aendern, a, now)?;
        if op == "list" {
            let list:Vec<_>=tx.query("SELECT DISTINCT ON(id) id,revision,state,data FROM katalog.lab_direct ORDER BY id,revision DESC",&[]).map_err(db)?.iter().map(|r|json!({"id":r.get::<_,String>(0),"revision":r.get::<_,i32>(1),"state":r.get::<_,String>(2),"data":r.get::<_,Value>(3)})).collect();
            let history:Vec<_>=tx.query("SELECT id,revision,state,actor,reason,created_at FROM katalog.lab_direct ORDER BY created_at DESC LIMIT 100",&[]).map_err(db)?.iter().map(|r|json!({"id":r.get::<_,String>(0),"revision":r.get::<_,i32>(1),"state":r.get::<_,String>(2),"actor":r.get::<_,String>(3),"reason":r.get::<_,String>(4),"date":r.get::<_,Timestamp>(5).to_string()})).collect();
            let orders:Vec<_>=tx.query("SELECT customer,number,gross,created_at FROM portal.test_order ORDER BY number DESC LIMIT 100",&[]).map_err(db)?.iter().map(|r|json!({"customer":r.get::<_,String>(0),"number":format!("LAB-{}",r.get::<_,i64>(1)),"gross":r.get::<_,i64>(2).to_string(),"date":r.get::<_,Timestamp>(3).to_string()})).collect();
            return Ok((
                200,
                json!({"direct":true,"list":list,"history":history,"orders":orders}),
            ));
        }
        let edit: Edit = koerper(a.koerper)?;
        if !text(&edit.reason) {
            return Err(f(400, "Reason required"));
        }
        tx.query_one("SELECT pg_advisory_xact_lock(701930)", &[])
            .map_err(db)?;
        let prev=tx.query_opt("SELECT revision,state,data FROM katalog.lab_direct WHERE id=$1 ORDER BY revision DESC LIMIT 1",&[&edit.id]).map_err(db)?;
        if prev.is_none() != edit.id.is_empty()
            || edit.base != prev.as_ref().map_or(0, |r| r.get::<_, i32>(0))
        {
            return Err(f(409, "Reload customer"));
        }
        if op == "invite" {
            if a.kopf(KOPF_BESTAETIGUNG).is_none() {
                return Err(f(403, "Confirm invitation"));
            }
            let level = Stufe::Kritisch;
            let approval = self.stufe(tx, wer, level, a, now)?;
            let row = prev.ok_or_else(|| f(409, "Unknown customer"))?;
            let data: Value = row.get(2);
            let index = edit.contact.ok_or_else(|| f(400, "Contact required"))?;
            let person = &data["contacts"][index];
            if row.get::<_, String>(1) != "approved" || person.is_null() {
                return Err(f(409, "Approval required"));
            }
            let email = person["email"]
                .as_str()
                .ok_or_else(|| f(400, "Contact required"))?;
            let name = person["name"]
                .as_str()
                .ok_or_else(|| f(400, "Name required"))?;
            let code = b64::encode(&self.zufall(32));
            let hash = Sha256::digest(code.as_bytes()).to_vec();
            if tx.execute("INSERT INTO portal.contact(customer,revision,email,display_name,handle,invite,expires)
              VALUES($1,$2,$3,$4,$5,$6,clock_timestamp()+interval '24 hours')
              ON CONFLICT(customer,email) DO UPDATE SET revision=$2,display_name=$4,handle=$5,invite=$6,expires=excluded.expires,active=true
              WHERE portal.contact.credential IS NULL",&[&edit.id,&edit.base,&email,&name,&self.zufall(32),&hash]).map_err(db)?!=1{return Err(f(409,"Passkey already bound"))}
            self.buchen(
                tx,
                wer,
                level,
                "admin.direct_customer",
                &edit.reason,
                approval,
                None,
                json!({"id":edit.id,"revision":edit.base,"contact":index,"action":"invite"}),
                now,
            )?;
            return Ok((200, json!({"code":code})));
        }
        let (state, data, level) = match op {
            "save" => {
                let p = edit.profile.ok_or_else(|| f(400, "Profile required"))?;
                if !p.valid() {
                    return Err(f(400, "Check customer"));
                }
                let emails: Vec<_> = p.contacts.iter().map(|c| c.email.to_lowercase()).collect();
                if tx.query_opt("SELECT 1 FROM (SELECT DISTINCT ON(id) id,data FROM katalog.lab_direct ORDER BY id,revision DESC) c WHERE id<>$1 AND (($2::text<>'' AND lower(data->>'uid')=lower($2)) OR EXISTS (SELECT FROM jsonb_array_elements(data->'contacts') e WHERE lower(e->>'email')=ANY($3::text[]))) LIMIT 1",&[&edit.id,&p.uid,&emails]).map_err(db)?.is_some(){return Err(f(409,"Duplicate email or VAT ID"))}
                for r in &p.rates {
                    if tx.query_opt("SELECT 1 FROM katalog.artikel WHERE artikelnummer=$1 AND status<>'ausgelaufen'",&[&r.sku]).map_err(db)?.is_none(){return Err(f(400,"Unknown SKU"))}
                }
                ("draft", json!(p), Stufe::Aendern)
            }
            "release" | "lock" => {
                let row = prev.ok_or_else(|| f(409, "Unknown customer"))?;
                let data: Value = row.get(2);
                let status: String = row.get(1);
                if op == "release" {
                    if a.kopf(KOPF_BESTAETIGUNG).is_none() {
                        return Err(f(403, "Confirm invoice access"));
                    }
                    if status != "draft" || data["limit"] == "0" {
                        return Err(f(409, "Draft with positive limit required"));
                    }
                    ("approved", data, Stufe::Kritisch)
                } else {
                    if status == "locked" {
                        return Err(f(409, "Already locked"));
                    }
                    ("locked", data, Stufe::Aendern)
                }
            }
            _ => return Err(f(400, "Action")),
        };
        let approval = self.stufe(tx, wer, level, a, now)?;
        let id = if edit.id.is_empty() {
            tx.query_one("INSERT INTO katalog.customer_ref(id) VALUES(katalog.next_code('customer')) RETURNING id",&[]).map_err(db)?.get(0)
        } else {
            edit.id
        };
        let revision = edit.base + 1;
        let event=self.buchen(tx,wer,level,"admin.direct_customer",&edit.reason,approval,None,json!({"id":id,"revision":revision,"state":state,"hash":hex::encode(Sha256::digest(data.to_string()))}),now)?;
        tx.execute("INSERT INTO katalog.lab_direct(id,revision,state,data,actor,reason,event_id) VALUES($1,$2,$3,$4,$5,$6,$7)",&[&id,&revision,&state,&data,&wer.name(),&edit.reason,&event]).map_err(db)?;
        tx.execute("UPDATE portal.contact SET active=false,invite=NULL,expires=NULL,session_hash=NULL,until_at=NULL WHERE customer=$1",&[&id]).map_err(db)?;
        if state == "approved" {
            tx.execute("UPDATE portal.contact SET revision=$2,active=true WHERE customer=$1 AND credential IS NOT NULL AND EXISTS (SELECT FROM jsonb_array_elements($3::jsonb) p WHERE p->>'name'=display_name AND p->>'email'=email)",&[&id,&revision,&data["contacts"]]).map_err(db)?;
        }
        Ok((200, json!({"id":id,"state":state,"revision":revision})))
    }
}
