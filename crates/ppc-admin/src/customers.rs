// Co-author: OpenAI Codex. AP-14 test import, independent of production accounts.
use super::*;
use std::collections::{BTreeMap, HashSet};

const PROFILES: [(&str, &str); 4] = [
    (
        "customers",
        include_str!("../../../docs/vorlagen/kunden-v1.csv"),
    ),
    (
        "addresses",
        include_str!("../../../docs/vorlagen/adressen-v1.csv"),
    ),
    (
        "balances",
        include_str!("../../../docs/vorlagen/offene-posten-v1.csv"),
    ),
    (
        "contracts",
        include_str!("../../../docs/vorlagen/vertraege-v1.csv"),
    ),
];
type Totals = BTreeMap<String, i64>;
type Rows = BTreeMap<String, Value>;

#[derive(Deserialize, serde::Serialize)]
#[serde(deny_unknown_fields)]
struct File {
    csv: String,
    fields: Vec<String>,
}
#[derive(Deserialize, serde::Serialize)]
#[serde(deny_unknown_fields)]
struct Input {
    source: String,
    version: u8,
    files: BTreeMap<String, File>,
    #[serde(skip_serializing)]
    proof: Option<String>,
}
fn valid(field: &str, s: &str) -> bool {
    if s.is_empty() {
        return matches!(field, "uid" | "firma" | "ansprechperson" | "ende");
    }
    if s.len() > 250 || s.starts_with(['=', '+', '-', '@']) || s.chars().any(char::is_control) {
        return false;
    }
    let digits = || s.bytes().all(|c| c.is_ascii_digit());
    match field {
        "email" => s.split_once('@').is_some_and(|(user, domain)| {
            !user.is_empty()
                && !domain.contains('@')
                && domain.to_lowercase().ends_with(".invalid")
                && !s.contains(char::is_whitespace)
        }),
        "land" | "waehrung" => {
            s.len() == if field == "land" { 2 } else { 3 }
                && s.bytes().all(|c| c.is_ascii_uppercase())
        }
        "gesperrt" => matches!(s, "ja" | "nein"),
        "kundentyp" => matches!(s, "firma" | "privat" | "direkt"),
        "art" => matches!(s, "rechnung" | "lieferung"),
        "zahlungsziel_tage" => digits() && s.parse::<u16>().is_ok_and(|v| v <= 365),
        "offen_cent" => digits() && s.len() <= 12,
        "menge" => digits() && s.parse::<u32>().is_ok_and(|v| v > 0),
        "beginn"
        | "ende"
        | "naechste_abrechnung"
        | "zuletzt_bis"
        | "faellig_am"
        | "wertstellung" => s.parse::<Date>().is_ok_and(|v| v.to_string() == s),
        "kundennummer" | "belegnummer" | "adress_id" | "vertragsnummer" | "artikelnummer" => {
            s.len() <= 80 && !s.contains(char::is_whitespace)
        }
        _ => true,
    }
}
fn check(input: &Input, mut seen: HashSet<String>) -> Result<(Rows, Value), Value> {
    let mut customers = Rows::new();
    let mut totals = Totals::new();
    let mut counts = json!({});
    if input.version != 1
        || !ppc_katalog::artikel::kennung_gueltig(&input.source)
        || !input.files.contains_key("customers")
        || input
            .files
            .keys()
            .any(|k| !PROFILES.iter().any(|(p, _)| p == k))
    {
        return Err(json!({"field":"source/version"}));
    }
    for (profile, sample) in PROFILES {
        let Some(file) = input.files.get(profile) else {
            continue;
        };
        let fields: Vec<_> = sample
            .trim_start_matches('\u{feff}')
            .lines()
            .next()
            .expect("embedded sample header")
            .split(';')
            .collect();
        let mut reader = csv::ReaderBuilder::new()
            .delimiter(b';')
            .from_reader(file.csv.as_bytes());
        let error = |row: usize, field: &str| json!({"profile":profile,"row":row,"field":field});
        let header = reader.headers().map_err(|_| error(1, "CSV"))?;
        if file.fields.len() != fields.len()
            || header.len() != fields.len()
            || header.iter().any(|h| {
                h.trim().is_empty()
                    || h.len() > 100
                    || h.trim() != h
                    || h.starts_with(['=', '+', '-', '@'])
            })
            || header.iter().collect::<HashSet<_>>().len() != fields.len()
            || file.fields.iter().collect::<HashSet<_>>().len() != fields.len()
        {
            return Err(error(1, "mapping"));
        }
        let indexes = file
            .fields
            .iter()
            .map(|name| {
                header
                    .iter()
                    .position(|h| h == name)
                    .ok_or_else(|| error(1, "mapping"))
            })
            .collect::<Result<Vec<_>, _>>()?;
        let mut count = 0;
        for (i, record) in reader.records().enumerate() {
            let line = i + 2;
            let r = record.map_err(|_| error(line, "CSV"))?;
            let mut data = json!({});
            for (&key, &idx) in fields.iter().zip(&indexes) {
                let val = r[idx].trim();
                if !valid(key, val) {
                    return Err(error(line, key));
                }
                data[key] = json!(val);
            }
            let val = |k: &str| data[k].as_str().unwrap_or_default();
            let id = val("kundennummer").to_owned();
            if profile == "customers" {
                if val("firma").is_empty() && val("ansprechperson").is_empty() {
                    return Err(error(line, "firma"));
                }
                if !unique(&mut seen, &data) {
                    return Err(error(line, "duplicate"));
                }
                customers.insert(id,json!({"customers":data,"addresses":[],"balances":[],"contracts":[],"totals":{}}));
            } else {
                let c = customers
                    .get_mut(&id)
                    .ok_or_else(|| error(line, "kundennummer"))?;
                let key = match profile {
                    "balances" => "belegnummer",
                    "contracts" => "vertragsnummer",
                    _ => "adress_id",
                };
                let scope = if profile == "addresses" {
                    id.as_str()
                } else {
                    ""
                };
                if !seen.insert(format!("{profile}:{scope}:{}", val(key))) {
                    return Err(error(line, key));
                }
                if profile == "balances" {
                    let amount = val("offen_cent")
                        .parse::<i64>()
                        .map_err(|_| error(line, "offen_cent"))?;
                    let currency = val("waehrung");
                    *totals.entry(currency.into()).or_default() += amount;
                    c["totals"][currency] = json!(
                        (c["totals"][currency]
                            .as_str()
                            .unwrap_or("0")
                            .parse::<i64>()
                            .map_err(|_| error(line, "offen_cent"))?
                            + amount)
                            .to_string()
                    );
                }
                if profile == "contracts"
                    && ((!val("ende").is_empty() && val("beginn") > val("ende"))
                        || val("zuletzt_bis") >= val("naechste_abrechnung"))
                {
                    return Err(error(line, "naechste_abrechnung"));
                }
                c[profile]
                    .as_array_mut()
                    .ok_or_else(|| error(line, "profile"))?
                    .push(data);
            }
            count += 1;
        }
        if count == 0 || count > 500 {
            return Err(error(1, "count"));
        }
        counts[profile] = json!(count);
    }
    let sums: BTreeMap<_, _> = totals
        .into_iter()
        .map(|(k, v)| (k, v.to_string()))
        .collect();
    Ok((customers, json!({"counts":counts,"totals":sums})))
}

fn unique(seen: &mut HashSet<String>, d: &Value) -> bool {
    for key in ["kundennummer", "email", "uid"] {
        let v = d[key].as_str().unwrap_or("").trim().to_lowercase();
        if !v.is_empty() && !seen.insert(format!("{key}:{v}")) {
            return false;
        }
    }
    let address = ["firma", "ansprechperson", "strasse", "plz", "land"]
        .map(|k| d[k].as_str().unwrap_or("").to_lowercase())
        .join("|");
    seen.insert(format!("address:{address}"))
}
fn hash(data: &impl serde::Serialize) -> String {
    hex::encode(Sha256::digest(
        serde_json::to_vec(data).expect("serializable import"),
    ))
}
impl Dienst {
    pub(super) fn customers(
        &self,
        tx: &mut Transaction<'_>,
        wer: &Wer,
        a: &Anfrage,
        now: Timestamp,
        op: &str,
    ) -> Erg {
        self.stufe(tx, wer, Stufe::Aendern, a, now)?;
        if op == "list" {
            let list: Vec<_> = tx
                .query(
                    "SELECT id,snapshot FROM katalog.lab_customer ORDER BY id",
                    &[],
                )
                .map_err(db)?
                .iter()
                .map(|r| json!({"id":r.get::<_,String>(0),"snapshot":r.get::<_,Value>(1)}))
                .collect();
            let history:Vec<_>=tx.query("SELECT source,summary,mapping,digest FROM katalog.lab_customer_batch ORDER BY created_at DESC LIMIT 50",&[]).map_err(db)?.iter().map(|r|json!({"source":r.get::<_,String>(0),"summary":r.get::<_,Value>(1),"mapping":r.get::<_,Value>(2),"digest":r.get::<_,String>(3)})).collect();
            return Ok((
                200,
                json!({"profiles":PROFILES.into_iter().collect::<BTreeMap<_,_>>(),"list":list,"history":history}),
            ));
        }
        let input: Input = koerper(a.koerper)?;
        let digest = hash(&input);
        tx.query_one("SELECT pg_advisory_xact_lock(701929)", &[])
            .map_err(db)?;
        if let Some(row) = tx
            .query_opt(
                "SELECT summary FROM katalog.lab_customer_batch WHERE digest=$1",
                &[&digest],
            )
            .map_err(db)?
        {
            return Ok((
                200,
                json!({"repeated":true,"digest":digest,"summary":row.get::<_,Value>(0)}),
            ));
        }
        let mut seen = HashSet::new();
        for row in tx
            .query("SELECT snapshot FROM katalog.lab_customer", &[])
            .map_err(db)?
        {
            let v: Value = row.get(0);
            unique(&mut seen, &v["customers"]);
            for (area, key) in [("contracts", "vertragsnummer"), ("balances", "belegnummer")] {
                for doc in v[area].as_array().into_iter().flatten() {
                    seen.insert(format!("{area}::{}", doc[key].as_str().unwrap_or_default()));
                }
            }
        }
        let (mut rows, summary) = match check(&input, seen) {
            Ok(batch) => batch,
            Err(error) => return Ok((200, json!({"error":error}))),
        };
        for (id, snapshot) in &mut rows {
            if let Some(row) = tx
                .query_opt(
                    "SELECT id FROM katalog.customer_ref WHERE external_ref=$1",
                    &[id],
                )
                .map_err(db)?
            {
                snapshot["reference"] = json!(row.get::<_, String>(0));
            }
        }
        let proof = hash(&(&digest, &rows));
        if op == "preview" {
            return Ok((
                200,
                json!({"digest":digest,"proof":proof,"rows":rows,"summary":summary}),
            ));
        }
        if input.proof.as_ref() != Some(&proof) {
            return Err(f(409, "Refresh preview"));
        }
        if a.kopf(KOPF_BESTAETIGUNG).is_none() {
            return Err(f(403, "Passkey required"));
        }
        let level = Stufe::Kritisch;
        let approval = self.stufe(tx, wer, level, a, now)?;
        let event = self.buchen(
            tx,
            wer,
            level,
            "admin.customer_import",
            "ShopLab AP-14 test import",
            approval,
            None,
            json!({"digest":digest,"summary":summary}),
            now,
        )?;
        let mapping = json!(
            input
                .files
                .iter()
                .map(|(k, f)| (k, &f.fields))
                .collect::<BTreeMap<_, _>>()
        );
        tx.execute("INSERT INTO katalog.lab_customer_batch(digest,source,summary,mapping,event_id) VALUES($1,$2,$3,$4,$5)",&[&digest,&input.source,&summary,&mapping,&event]).map_err(db)?;
        for (external, snapshot) in &rows {
            let id = if let Some(id) = snapshot["reference"].as_str() {
                id.to_string()
            } else {
                tx.query_one("INSERT INTO katalog.customer_ref(id,external_ref) VALUES(katalog.next_code('customer'),$1) RETURNING id",&[external]).map_err(|_|f(409,"Reference changed"))?.get(0)
            };
            tx.execute(
                "INSERT INTO katalog.lab_customer(id,digest,snapshot) VALUES($1,$2,$3)",
                &[&id, &digest, snapshot],
            )
            .map_err(db)?;
        }
        let actual:Rows=tx.query("SELECT r.external_ref,c.snapshot FROM katalog.lab_customer c JOIN katalog.customer_ref r USING(id) WHERE digest=$1",&[&digest]).map_err(db)?.iter().map(|r|(r.get(0),r.get(1))).collect();
        if actual != rows {
            return Err(f(409, "Reconciliation failed"));
        }
        Ok((
            201,
            json!({"digest":digest,"summary":summary,"verified":true}),
        ))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn sample() -> Input {
        Input {
            source: "lab".into(),
            version: 1,
            proof: None,
            files: PROFILES
                .into_iter()
                .map(|(k, s)| {
                    (
                        k.into(),
                        File {
                            csv: s.into(),
                            fields: s
                                .lines()
                                .next()
                                .unwrap()
                                .trim_start_matches('\u{feff}')
                                .split(';')
                                .map(String::from)
                                .collect(),
                        },
                    )
                })
                .collect(),
        }
    }
    #[test]
    fn reconcile() {
        let mut i = sample();
        let (rows, s) = check(&i, HashSet::new()).unwrap();
        assert_eq!(rows["000001"]["totals"]["EUR"], "1200");
        assert_eq!(s["counts"]["contracts"], 1);
        let file = i.files.get_mut("customers").unwrap();
        file.csv = file
            .csv
            .replace("Muster GmbH", "\"Müller; GmbH\"")
            .replacen("firma;", "company;", 1);
        file.fields[1] = "company".into();
        assert_eq!(
            check(&i, HashSet::new()).unwrap().0["000001"]["customers"]["firma"],
            "Müller; GmbH"
        );
    }
    #[test]
    fn reject_invalid() {
        for (p, from, to) in [
            ("customers", "Muster GmbH", "=1"),
            ("customers", "example.invalid", "example.org"),
            ("balances", "1200", ""),
            ("balances", "000001", "000002"),
            ("contracts", "2027-02-01", "2027-01-30"),
        ] {
            let mut i = sample();
            let file = i.files.get_mut(p).unwrap();
            file.csv = file.csv.replace(from, to);
            assert!(check(&i, HashSet::new()).is_err());
        }
    }
}
