// Co-author: OpenAI Codex. ShopLab only, with one synthetic customer.
use super::*;
use ppc_docgen::lab::{KINDS, Layout, sample};
pub(super) const CUSTOMER: &str = "K-100042";

pub(super) fn latest(tx: &mut Transaction<'_>, scope: &str) -> Result<(i32, Value), F> {
    let row=tx.query_opt("SELECT revision,settings FROM outbox.edition WHERE scope=$1 ORDER BY revision DESC LIMIT 1",&[&scope]).map_err(db)?;
    Ok(row.map_or((1, Value::Null), |r| (r.get(0), r.get(1))))
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Edit {
    scope: String,
    base: i32,
    settings: Value,
    reason: String,
    restore: Option<i32>,
}

fn validate(kind: &str, settings: Value) -> Result<Layout, F> {
    let layout: Layout = serde_json::from_value(settings).map_err(|_| f(400, "Invalid fields"))?;
    if !KINDS.contains(&kind) || !layout.valid() {
        return Err(f(400, "Invalid layout"));
    }
    Ok(layout)
}

impl Dienst {
    pub(super) fn templates(
        &self,
        tx: &mut Transaction<'_>,
        wer: &Wer,
        a: &Anfrage,
        now: Timestamp,
    ) -> Erg {
        self.stufe(tx, wer, Stufe::Aendern, a, now)?;
        let rows=tx.query("SELECT scope,revision,settings,actor,reason,created_at,restored_from FROM outbox.edition ORDER BY revision DESC",&[]).map_err(db)?;
        let versions:Vec<_>=rows.iter().map(|r|json!({"scope":r.get::<_,String>(0),"revision":r.get::<_,i32>(1),"settings":r.get::<_,Value>(2),"actor":r.get::<_,String>(3),"reason":r.get::<_,String>(4),"at":r.get::<_,Timestamp>(5).to_string(),"restore":r.get::<_,Option<i32>>(6)})).collect();
        let rows=tx.query("SELECT id,kind,revision,attachment_sha256,created_at,printed_at,pdf IS NOT NULL AND created_at>now()-interval '24 hours' FROM outbox.paper_sample ORDER BY created_at DESC LIMIT 100",&[]).map_err(db)?;
        let paper:Vec<_>=rows.iter().map(|r|json!({"id":r.get::<_,Uuid>(0),"kind":r.get::<_,String>(1),"revision":r.get::<_,i32>(2),"sha256":r.get::<_,String>(3),"at":r.get::<_,Timestamp>(4).to_string(),"printed":r.get::<_,Option<Timestamp>>(5).map(|d|d.to_string()),"available":r.get::<_,bool>(6)})).collect();
        Ok((
            200,
            json!({"versions":versions,"paper":paper,"customer":CUSTOMER}),
        ))
    }

    pub(super) fn template_action(
        &self,
        tx: &mut Transaction<'_>,
        wer: &Wer,
        a: &Anfrage,
        now: Timestamp,
        action: &str,
    ) -> Erg {
        self.stufe(tx, wer, Stufe::Aendern, a, now)?;
        if action == "printed" {
            #[derive(Deserialize)]
            #[serde(deny_unknown_fields)]
            struct Printed {
                id: Uuid,
            }
            let p: Printed = koerper(a.koerper)?;
            let event = self.buchen(
                tx,
                wer,
                Stufe::Aendern,
                "admin.paper_printed",
                "Manual print confirmation",
                Bestaetigung::Keine,
                None,
                json!({"sample":p.id}),
                now,
            )?;
            if tx.execute("UPDATE outbox.paper_sample SET printed_at=now(),print_event=$1 WHERE id=$2 AND printed_at IS NULL AND created_at>now()-interval '24 hours'",&[&event,&p.id]).map_err(db)?!=1{return Err(f(409,"Refresh print list"))}
            return Ok((200, json!({"printed":true})));
        }
        let edit: Edit = koerper(a.koerper)?;
        let scope = edit.scope.as_str();
        if action == "preview" {
            let style = validate(scope, edit.settings)?;
            let pdf =
                sample(scope, Uuid::nil(), Some(&style)).ok_or_else(|| f(422, "Render failed"))?;
            return Ok((
                200,
                json!({"pdf":b64::encode(&pdf.inhalt),"sha256":hex::encode(pdf.sha256)}),
            ));
        }
        let customer = scope == CUSTOMER;
        if !(customer || KINDS.contains(&scope))
            || edit.reason.trim().is_empty()
            || edit.reason.chars().count() > 250
        {
            return Err(f(400, "Invalid change"));
        }
        let (level, approval) = if customer {
            (Stufe::Aendern, Bestaetigung::Keine)
        } else {
            if a.kopf(KOPF_BESTAETIGUNG).is_none() {
                return Err(f(403, "Confirm this revision"));
            }
            (
                Stufe::Kritisch,
                self.stufe(tx, wer, Stufe::Kritisch, a, now)?,
            )
        };
        tx.query_one(
            "SELECT pg_advisory_xact_lock(701925,hashtext($1))",
            &[&scope],
        )
        .map_err(db)?;
        let (base, _) = latest(tx, scope)?;
        if base != edit.base {
            return Err(f(409, "Stale revision"));
        }
        let settings = match edit.restore {
            Some(n) if n < 1 || n >= base => return Err(f(400, "Invalid revision")),
            Some(1) => Value::Null,
            Some(n) => tx
                .query_one(
                    "SELECT settings FROM outbox.edition WHERE scope=$1 AND revision=$2",
                    &[&scope, &n],
                )
                .map_err(db)?
                .get(0),
            None => edit.settings,
        };
        if customer {
            if edit.restore.is_some() || !(settings == "paper" || settings == "email") {
                return Err(f(400, "Unknown route"));
            }
        } else {
            let style = if settings.is_null() && edit.restore.is_some() {
                None
            } else {
                Some(validate(scope, settings.clone())?)
            };
            sample(scope, Uuid::nil(), style.as_ref()).ok_or_else(|| f(422, "Render failed"))?;
        }
        let revision = base + 1;
        let event=self.buchen(tx,wer,level,if customer{"admin.sample_delivery"}else{"admin.template_release"},&edit.reason,approval,None,json!({"scope":scope,"revision":revision,"restored_from":edit.restore,"settings_sha256":hex::encode(Sha256::digest(settings.to_string()))}),now)?;
        tx.execute("INSERT INTO outbox.edition(scope,revision,settings,actor,reason,restored_from,event_id) VALUES($1,$2,$3,$4,$5,$6,$7)",&[&scope,&revision,&settings,&wer.name(),&edit.reason,&edit.restore,&event]).map_err(db)?;
        Ok((201, json!({"revision":revision})))
    }
}
