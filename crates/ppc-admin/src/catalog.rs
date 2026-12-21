// Co-author: OpenAI Codex. ShopLab staging and release boundary.
use super::*;
use ppc_katalog::{Betrag, Bp, Rundung, artikel, db as store};
use serde::Serialize;

#[derive(Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
struct Product {
    number: String,
    name: String,
    maker: String,
    group: String,
    #[serde(default)]
    extra: Vec<String>,
    mpn: String,
    #[serde(default)]
    batch: String,
    #[serde(default)]
    features: Attrs,
    #[serde(default)]
    resolved: Attrs,
    gtin: String,
    description: String,
    specs: String,
    variant: String,
    supplier: String,
    cost: i64,
    quantity: i32,
    image: String,
}

impl Product {
    fn article(&self) -> Result<artikel::Artikel, F> {
        let a = artikel::Artikel {
            artikelnummer: self.number.clone(),
            name: self.name.clone(),
            hersteller_id: self.maker.clone(),
            gruppe_id: self.group.clone(),
            mpn: (!self.mpn.is_empty()).then(|| self.mpn.clone()),
            gtin: (!self.gtin.is_empty()).then(|| self.gtin.clone()),
            beschreibung: self.description.clone(),
            aufschlag: None,
            mindestaufschlag: None,
            produktrabatt: Bp(0),
            zoll: Betrag(0),
            paketabgabe: Betrag(0),
        };
        a.pruefen().map_err(|_| f(400, "Invalid article"))?;
        if self.name.trim().is_empty()
            || self.number == "A-000000"
            || self.specs.len() > 3000
            || self.description.len() > 6000
            || self.variant.len() > 100
            || !(100..=10_000_000_000).contains(&self.cost)
            || !(0..=1_000_000).contains(&self.quantity)
        {
            return Err(f(400, "Invalid fields"));
        }
        if !self.image.is_empty() {
            let bytes = b64::decode(&self.image).ok_or_else(|| f(400, "Invalid image"))?;
            let format =
                ppc_katalog::medien::erkennen(&bytes).map_err(|_| f(400, "Invalid image"))?;
            if bytes.len() > 32000
                || format.mime != "image/jpeg"
                || !matches!(format.masse, Some((200..=800, 200..=800)))
                || !bytes.ends_with(&[255, 217])
            {
                return Err(f(400, "Invalid JPEG"));
            }
        }
        Ok(a)
    }
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Master {
    kind: String,
    #[serde(default)]
    parents: Vec<String>,
    #[serde(default)]
    defaults: Attrs,
    rule: Option<Rule>,
    id: String,
    name: String,
    country: String,
    markup: i32,
    minimum: i32,
    reason: String,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Change {
    number: String,
    base: i32,
    reason: String,
    product: Option<Product>,
    gross: Option<i64>,
    existing: Option<bool>,
    external: Option<bool>,
}

impl Dienst {
    pub(super) fn catalog_list(
        &self,
        tx: &mut Transaction<'_>,
        wer: &Wer,
        a: &Anfrage,
        now: Timestamp,
    ) -> Erg {
        self.stufe(tx, wer, Stufe::Aendern, a, now)?;
        let mut result = json!({"legacy":legacy_import()});
        for (kind, sql) in [
            (
                "makers",
                "SELECT id,name,land::text FROM katalog.hersteller ORDER BY name",
            ),
            (
                "groups",
                "SELECT id,name,aufschlag_bp::text||'/'||mindestaufschlag_bp::text||'/'||rundung FROM katalog.artikelgruppe WHERE ust_bp=2000 ORDER BY name",
            ),
            (
                "suppliers",
                "SELECT id,name,''::text FROM einkauf.lieferant WHERE NOT gesperrt ORDER BY name",
            ),
        ] {
            result[kind]=Value::Array(tx.query(sql,&[]).map_err(db)?.iter().map(|r|json!({"id":r.get::<_,String>(0),"name":r.get::<_,String>(1),"info":r.get::<_,String>(2)})).collect());
        }
        result["registry"]=Value::Array(tx.query("SELECT r.code,r.kind,r.source_key,coalesce(h.name,g.name,l.name,d.data->>'name',c.external_ref,a.name,'') FROM katalog.number_register r
 LEFT JOIN katalog.hersteller h ON r.kind='maker' AND r.source_key=h.id
 LEFT JOIN katalog.artikelgruppe g ON r.kind='group' AND r.source_key=g.id
 LEFT JOIN einkauf.lieferant l ON r.kind='supplier' AND r.source_key=l.id
 LEFT JOIN katalog.customer_ref c ON r.kind='customer' AND r.source_key=c.id
 LEFT JOIN LATERAL (SELECT data FROM katalog.lab_direct WHERE id=c.id ORDER BY revision DESC LIMIT 1) d ON true LEFT JOIN katalog.artikel a ON r.kind='article' AND r.source_key=a.artikelnummer
 ORDER BY r.kind,r.code",&[]).map_err(db)?.iter().map(|r|json!({"code":r.get::<_,String>(0),"kind":r.get::<_,String>(1),"key":r.get::<_,String>(2),"name":r.get::<_,String>(3)})).collect());
        result["paths"] = tx
            .query_one(
                "SELECT coalesce(jsonb_object_agg(id,path),'{}') FROM katalog.paths",
                &[],
            )
            .map_err(db)?
            .get(0);
        result["edges"] = Value::Array(
            tx.query(
                "SELECT child,parent FROM katalog.group_parent ORDER BY child,main DESC,parent",
                &[],
            )
            .map_err(db)?
            .iter()
            .map(|r| json!([r.get::<_, String>(0), r.get::<_, String>(1)]))
            .collect(),
        );
        result["settings"]=tx.query_one("SELECT coalesce(jsonb_object_agg(id,jsonb_build_object('defaults',lab_defaults,'rule',lab_rule)),'{}') FROM katalog.artikelgruppe",&[]).map_err(db)?.get(0);
        result["items"]=Value::Array(tx.query("SELECT a.artikelnummer,a.name,coalesce(v.state,'draft'),coalesce(v.revision,0),v.gross,coalesce(v.data-'image',jsonb_build_object('number',a.artikelnummer,'name',a.name,'maker',a.hersteller_id,'group',a.gruppe_id,'mpn',a.mpn,'gtin',a.gtin,'description',a.beschreibung)),coalesce(length(v.data->>'image')>0,false)
 FROM katalog.artikel a LEFT JOIN LATERAL (SELECT * FROM katalog.lab_revision WHERE number=a.artikelnummer ORDER BY revision DESC LIMIT 1) v ON true ORDER BY a.geaendert DESC,a.artikelnummer LIMIT 1000",&[]).map_err(db)?.iter().map(|r|json!({"number":r.get::<_,String>(0),"name":r.get::<_,String>(1),"state":r.get::<_,String>(2),"revision":r.get::<_,i32>(3),"gross":r.get::<_,Option<i64>>(4),"data":r.get::<_,Value>(5),"photo":r.get::<_,bool>(6)})).collect());
        Ok((200, result))
    }
    pub(super) fn catalog_action(
        &self,
        tx: &mut Transaction<'_>,
        wer: &Wer,
        a: &Anfrage,
        now: Timestamp,
        action: &str,
    ) -> Erg {
        let approval = self.stufe(tx, wer, Stufe::Aendern, a, now)?;
        if action == "master" {
            let mut m: Master = koerper(a.koerper)?;
            if m.kind != "parents" {
                if !matches!(m.kind.as_str(), "supplier" | "group" | "maker" | "customer") {
                    return Err(f(400, "Type"));
                }
                m.id = tx
                    .query_one("SELECT katalog.next_code($1)", &[&m.kind])
                    .map_err(db)?
                    .get(0);
            }
            if !artikel::kennung_gueltig(&m.id)
                || m.name.trim().is_empty()
                || m.name.len() > 200
                || !(0..=100000).contains(&m.markup)
                || !(0..=100000).contains(&m.minimum)
            {
                return Err(f(400, "Invalid master data"));
            }
            match m.kind.as_str(){
 "parents"=>Ok(()),
 "customer" if legacy_import()=>tx.execute("INSERT INTO katalog.customer_ref(id,external_ref) VALUES($1,$2)",&[&m.id,&m.name]).map(|_|()).map_err(|e|e.to_string()),
 "maker"=>store::hersteller_anlegen(tx,&artikel::Hersteller{id:m.id.clone(),name:m.name,marke:None,land:m.country,postanschrift:None,email:None,eu_verantwortlich:None}),
 "group"=>store::gruppe_anlegen(tx,&artikel::Gruppe{id:m.id.clone(),name:m.name,aufschlag:Bp(m.markup.into()),mindestaufschlag:Bp(m.minimum.into()),rabatt:Bp(0),ust:Bp(2000),rundung:Rundung::Cent}),
 "supplier"=>store::lieferant_anlegen(tx,&m.id,&m.name,100,60,Betrag(0),&serde_json::from_value(json!({"spalten":{"haendlernummer":"sku","ek_netto":"cost","bestand":"quantity"}})).map_err(|_|f(500,"Format"))?),
 _=>return Err(f(400,"Unknown type"))
 }.map_err(|_|f(409,"Invalid or duplicate ID"))?;
            if matches!(m.kind.as_str(), "parents" | "group") {
                tx.query_one("SELECT pg_advisory_xact_lock(701927)", &[])
                    .map_err(db)?;
                if m.parents.len() > 32
                    || tx
                        .query_opt("SELECT id FROM katalog.artikelgruppe WHERE id=$1", &[&m.id])
                        .map_err(db)?
                        .is_none()
                {
                    return Err(f(400, "Invalid group"));
                }
                if m.kind == "parents" {
                    if tx.query_opt("WITH RECURSIVE children(id) AS (SELECT $1::text UNION SELECT child FROM katalog.group_parent JOIN children ON parent=children.id) SELECT 1 FROM katalog.artikel a WHERE a.status='aktiv' AND (a.gruppe_id IN (SELECT id FROM children) OR EXISTS(SELECT FROM katalog.extra_group WHERE sku=a.artikelnummer AND group_id IN (SELECT id FROM children))) LIMIT 1",&[&m.id]).map_err(db)?.is_some(){return Err(f(409,"Withdraw first"))}
                    tx.execute("DELETE FROM katalog.group_parent WHERE child=$1", &[&m.id])
                        .map_err(db)?;
                }
                if !attributes(&m.defaults) {
                    return Err(f(400, "Invalid defaults"));
                }
                if let Some(rule) = &m.rule
                    && (rule.key.is_empty() != rule.value.is_empty()
                        || rule.key.len() > 60
                        || rule.value.len() > 160
                        || !(0..=100_000_000).contains(&rule.ceiling)
                        || (rule.key.is_empty() && rule.ceiling == 0 && !rule.available)
                        || (rule.minimum
                            && (rule.value.len() > 12
                                || rule.value.is_empty()
                                || !rule.value.bytes().all(|x| x.is_ascii_digit()))))
                {
                    return Err(f(400, "Invalid filter"));
                }
                tx.execute(
                    "UPDATE katalog.artikelgruppe SET lab_defaults=$2,lab_rule=$3 WHERE id=$1",
                    &[
                        &m.id,
                        &json!(m.defaults),
                        &m.rule.as_ref().map(|r| json!(r)),
                    ],
                )
                .map_err(db)?;
                for (i, parent) in m.parents.iter().enumerate() {
                    tx.execute(
                        "INSERT INTO katalog.group_parent(child,parent,main) VALUES($1,$2,$3)",
                        &[&m.id, parent, &(i == 0)],
                    )
                    .map_err(|_| f(409, "Cycle or invalid parent"))?;
                }
            }
            self.buchen(
                tx,
                wer,
                Stufe::Aendern,
                "admin.catalog_master",
                &m.reason,
                approval,
                None,
                json!({"kind":m.kind,"id":m.id,"parents":m.parents,"rule":m.rule,"defaults":m.defaults}),
                now,
            )?;
            return Ok((201, json!({"id":m.id})));
        }
        let mut change: Change = koerper(a.koerper)?;
        if action == "save" && change.number.is_empty() && change.existing != Some(true) {
            change.number = tx
                .query_one("SELECT katalog.next_code('article')", &[])
                .map_err(db)?
                .get(0);
            if let Some(p) = &mut change.product {
                p.number.clone_from(&change.number);
            }
        }
        let nr = &change.number;
        if !artikel::artikelnummer_gueltig(nr) {
            return Err(f(400, "Invalid number"));
        }
        if action == "publish" {
            tx.query_one("SELECT pg_advisory_xact_lock(701927)", &[])
                .map_err(db)?;
        }
        if action == "history" {
            let rows=tx.query("SELECT revision,state,gross,reason,actor,created_at,data->>'image' FROM katalog.lab_revision WHERE number=$1 ORDER BY revision DESC LIMIT 100",&[nr]).map_err(db)?;
            let history:Vec<_>=rows.iter().map(|r|json!({"revision":r.get::<_,i32>(0),"state":r.get::<_,String>(1),"gross":r.get::<_,i64>(2),"reason":r.get::<_,String>(3),"actor":r.get::<_,String>(4),"date":r.get::<_,Timestamp>(5).to_string()})).collect();
            return Ok((
                200,
                json!({"history":history,"image":rows.first().map(|r|r.get::<_,String>(6))}),
            ));
        }

        tx.query_one("SELECT pg_advisory_xact_lock(701926,hashtext($1))", &[nr])
            .map_err(db)?;
        let prev=tx.query_opt("SELECT revision,state,data,gross FROM katalog.lab_revision WHERE number=$1 ORDER BY revision DESC LIMIT 1",&[nr]).map_err(db)?;
        let base = prev.as_ref().map_or(0, |r| r.get::<_, i32>(0));
        if base != change.base
            || prev
                .as_ref()
                .is_some_and(|r| r.get::<_, String>(1) == "archived")
        {
            return Err(f(409, "Reload catalog"));
        }
        let actor = wer.name();
        let z = store::Zeit {
            jetzt: now,
            datum: geschaeftsdatum(now),
        };
        let mut level = Stufe::Aendern;
        let mut approval = approval;
        let (state, data, gross) = if action == "save" {
            let mut p = change.product.ok_or_else(|| f(400, "Missing product"))?;
            if &p.number != nr {
                return Err(f(400, "Number mismatch"));
            }
            p.mpn = p.mpn.trim().to_string();
            p.batch = p.batch.trim().to_string();
            if p.mpn.is_empty()
                || p.batch.chars().count() > 80
                || p.batch.chars().any(char::is_control)
            {
                return Err(f(400, "Check MPN and batch"));
            }
            let batch = (!p.batch.is_empty()).then_some(p.batch.as_str());
            p.resolved = resolve(tx, &p)?;
            let article = p.article()?;
            if p.extra.len() > 64 || p.extra.contains(&p.group) {
                return Err(f(400, "Invalid memberships"));
            }
            if let Some(row) = tx
                .query_opt(
                    "SELECT status FROM katalog.artikel WHERE artikelnummer=$1 FOR UPDATE",
                    &[nr],
                )
                .map_err(db)?
            {
                if base == 0
                    && (change.existing != Some(true) || row.get::<_, String>(0) != "entwurf")
                {
                    return Err(f(409, "Not managed here"));
                }
                tx.execute("UPDATE katalog.artikel SET hersteller_id=$2,gruppe_id=$3,gtin=$4,mpn=$5,name=$6,beschreibung=$7,geaendert=$8,source_id=$9,batch=$10 WHERE artikelnummer=$1",&[nr,&p.maker,&p.group,&article.gtin,&article.mpn,&p.name,&p.description,&now,&p.supplier,&batch]).map_err(|_|f(409,"Check article references"))?;
                store::status_setzen(tx, nr, "entwurf", &actor, &z)
                    .map_err(|_| f(409, "Status"))?;
            } else {
                store::insert_sourced(tx, &article, &actor, &z, Some(&p.supplier), batch)
                    .map_err(|_| f(409, "Check article references"))?;
            }
            tx.execute("DELETE FROM katalog.extra_group WHERE sku=$1", &[nr])
                .map_err(db)?;
            for group in &p.extra {
                tx.execute(
                    "INSERT INTO katalog.extra_group(sku,group_id) VALUES($1,$2)",
                    &[nr, group],
                )
                .map_err(|_| f(409, "Invalid membership"))?;
            }
            let quote = store::lab_quote(tx, nr, &p.supplier, Betrag(p.cost))
                .map_err(|_| f(409, "Check supplier and margin"))?;
            ("draft", json!(p), quote.brutto.0)
        } else {
            let row = prev.ok_or_else(|| f(409, "Save first"))?;
            let data: Value = row.get(2);
            let gross: i64 = row.get(3);
            let (state, status) = match action {
                "publish" => {
                    if a.kopf(KOPF_BESTAETIGUNG).is_none() || change.external != Some(true) {
                        return Err(f(403, "Confirm publication"));
                    }
                    level = Stufe::Kritisch;
                    approval = self.stufe(tx, wer, level, a, now)?;
                    let p: Product = serde_json::from_value(data.clone())
                        .map_err(|_| f(409, "Invalid draft"))?;
                    if p.mpn.trim().is_empty() || p.resolved != resolve(tx, &p)? {
                        return Err(f(409, "Refresh draft"));
                    }
                    let quote = store::lab_quote(tx, nr, &p.supplier, Betrag(p.cost))
                        .map_err(|_| f(409, "Check supplier"))?;
                    if row.get::<_, String>(1) != "draft"
                        || p.quantity < 1
                        || change.gross != Some(gross)
                        || gross != quote.brutto.0
                    {
                        return Err(f(409, "Check quote or availability"));
                    }
                    tx.execute("INSERT INTO lager.artikel_lagerregel(artikelnummer,lager_id,art,geaendert) SELECT $1,id,'extern_genuegt',$2 FROM lager.lager WHERE aktiv AND verkauf ON CONFLICT DO NOTHING",&[nr,&now]).map_err(db)?;
                    store::lab_publish(tx, nr, &p.supplier, &quote, &actor, &z)
                        .map_err(|_| f(409, "Price"))?;
                    ("active", "aktiv")
                }
                "lock" => ("locked", "entwurf"),
                "archive" => ("archived", "ausgelaufen"),
                _ => return Err(f(400, "Action")),
            };
            store::status_setzen(tx, nr, status, &actor, &z).map_err(|_| f(409, "Status"))?;
            (state, data, gross)
        };
        let revision = base + 1;
        let event=self.buchen(tx,wer,level,"admin.catalog_change",&change.reason,approval,None,json!({"number":nr,"revision":revision,"state":state,"gross":gross.to_string(),"hash":hex::encode(Sha256::digest(data.to_string()))}),now)?;
        tx.execute("INSERT INTO katalog.lab_revision(number,revision,state,data,gross,actor,reason,event_id) VALUES($1,$2,$3,$4,$5,$6,$7,$8)",&[nr,&revision,&state,&data,&gross,&actor,&change.reason,&event]).map_err(db)?;
        Ok((
            200,
            json!({"number":nr,"revision":revision,"state":state,"gross":gross}),
        ))
    }
}

type Attrs = std::collections::BTreeMap<String, String>;
#[derive(Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
struct Rule {
    key: String,
    value: String,
    minimum: bool,
    ceiling: i64,
    available: bool,
}
fn attributes(map: &Attrs) -> bool {
    map.len() <= 32
        && map.iter().all(|(k, v)| {
            !k.trim().is_empty()
                && k.len() <= 60
                && !k.contains('=')
                && !v.trim().is_empty()
                && v.len() <= 160
                && !k.chars().chain(v.chars()).any(char::is_control)
        })
}
fn resolve(tx: &mut Transaction<'_>, p: &Product) -> Result<Attrs, F> {
    let mut out = Attrs::new();
    for r in tx.query("WITH RECURSIVE tree(id,n) AS (SELECT $1::text,0 UNION ALL SELECT parent,n+1 FROM katalog.group_parent JOIN tree ON child=id WHERE main) SELECT lab_defaults FROM tree JOIN katalog.artikelgruppe USING(id) ORDER BY n DESC",&[&p.group]).map_err(db)?{
   let attrs:Attrs=serde_json::from_value(r.get(0)).map_err(|_|f(409,"Defaults"))?;
   out.extend(attrs);
 }
    out.extend(p.features.clone());
    if !attributes(&out) {
        return Err(f(400, "Check attributes"));
    }
    Ok(out)
}
