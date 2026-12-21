//! Transactional outbox. Co-author: OpenAI Codex.
//! A worker must use a stable job ID at the recipient. Lost acknowledgements
//! require reconciliation, never an unconditional replay.
use postgres::{Client, Error, Transaction};
use uuid::Uuid;

pub const RETRY_PROBE: &str = "lab.retry_probe";
pub const PROBE: &str = "catalog.draft_probe";

pub fn enqueue(
    tx: &mut Transaction<'_>,
    event: Uuid,
    purpose: &str,
    revision: i32,
) -> Result<Uuid, Error> {
    tx.execute(
        "INSERT INTO outbox.job(id,event_id,purpose,revision) VALUES($1,$2,$3,$4)
       ON CONFLICT(event_id,purpose,revision) DO NOTHING",
        &[&Uuid::new_v4(), &event, &purpose, &revision],
    )?;
    Ok(tx
        .query_one(
            "SELECT id FROM outbox.job WHERE event_id=$1 AND purpose=$2 AND revision=$3",
            &[&event, &purpose, &revision],
        )?
        .get(0))
}

#[derive(Debug)]
pub struct Claim {
    pub id: Uuid,
    pub event: Uuid,
    pub revision: i32,
    pub generation: i32,
    lease: Uuid,
}

#[derive(Debug)]
pub enum Outcome {
    Accepted,
    Temporary,
    Permanent,
    Unknown,
}

/// End the claim transaction before any network call. The lease fences stale workers.
pub fn claim(c: &mut Client, purpose: &str) -> Result<Option<Claim>, Error> {
    let lease = Uuid::new_v4();
    let mut tx = c.transaction()?;
    tx.execute("UPDATE outbox.job SET state='uncertain',lease=NULL,lease_until=NULL,error_code='lease_lost'
 WHERE purpose=$1 AND state='running' AND lease_until<=now()",&[&purpose])?;
    tx.execute(
        "UPDATE outbox.job SET state='expired',error_code='expired'
 WHERE purpose=$1 AND state IN ('queued','failed') AND expires_at<=now()",
        &[&purpose],
    )?;
    let row = tx.query_opt(
        "WITH due AS (SELECT id FROM outbox.job WHERE purpose=$1 AND state='queued'
 AND next_at<=now() AND expires_at>now() ORDER BY next_at,id LIMIT 1 FOR UPDATE SKIP LOCKED)
 UPDATE outbox.job j SET state='running',attempts=attempts+1,lease=$2,
 lease_until=least(clock_timestamp()+interval '60 seconds',expires_at),error_code=NULL
 FROM due WHERE j.id=due.id RETURNING j.id,j.event_id,j.revision,j.generation",
        &[&purpose, &lease],
    )?;
    tx.commit()?;
    Ok(row.map(|r| Claim {
        id: r.get(0),
        event: r.get(1),
        revision: r.get(2),
        generation: r.get(3),
        lease,
    }))
}

pub fn finish(c: &mut Client, job: &Claim, result: Outcome) -> Result<bool, Error> {
    let result = match result {
        Outcome::Accepted => "done",
        Outcome::Temporary => "temporary",
        Outcome::Permanent => "permanent",
        Outcome::Unknown => "unknown",
    };
    Ok(c.execute(
        "UPDATE outbox.job SET
 state=CASE WHEN $3='done' THEN 'done' WHEN $3='unknown' THEN 'uncertain'
 WHEN $3='permanent' OR attempts>=5 THEN 'failed' ELSE 'queued' END,
 next_at=clock_timestamp()+interval '30 seconds'*(1 << (attempts-1)),
 completed_at=CASE WHEN $3='done' THEN clock_timestamp() END,
 error_code=NULLIF($3,'done'),lease=NULL,lease_until=NULL
 WHERE id=$1 AND lease=$2 AND state='running' AND lease_until>clock_timestamp()",
        &[&job.id, &job.lease, &result],
    )? == 1)
}

/// Only a confirmed failure can be re-released. A generation prevents stale UI requests.
/// The caller books the reason and actor through the normal journal in this transaction.
pub fn release(tx: &mut Transaction<'_>, id: Uuid, generation: i32) -> Result<bool, Error> {
    Ok(tx.execute(
        "UPDATE outbox.job SET state='queued',attempts=0,generation=generation+1,
 next_at=clock_timestamp(),error_code=NULL WHERE id=$1 AND generation=$2 AND state='failed'
 AND expires_at>clock_timestamp()",
        &[&id, &generation],
    )? == 1)
}

/// Local-only receiver. Insertion and acknowledgement intentionally commit separately.
pub fn probe_once(c: &mut Client) -> Result<bool, Error> {
    let draft = receive_probe(c, PROBE)?;
    let retry = receive_probe(c, RETRY_PROBE)?;
    Ok(draft || retry)
}

fn receive_probe(c: &mut Client, purpose: &str) -> Result<bool, Error> {
    let job = claim(c, purpose)?;
    // Only this receiver has an atomic, idempotent insert and an authoritative receipt lookup.
    c.execute("UPDATE outbox.job j SET
 state=CASE WHEN r.job_id IS NOT NULL THEN 'done' WHEN expires_at<=now() THEN 'expired'
 WHEN attempts>=5 THEN 'failed' ELSE 'queued' END,
 completed_at=r.received_at,next_at=clock_timestamp()+interval '30 seconds'*(1 << (attempts-1)),
 error_code=CASE WHEN r.job_id IS NOT NULL THEN NULL WHEN expires_at<=now() THEN 'expired' ELSE 'temporary' END
 FROM (SELECT x.id,p.job_id,p.received_at FROM outbox.job x LEFT JOIN outbox.probe_receipt p ON p.job_id=x.id
 WHERE x.state='uncertain' AND x.purpose=$1) r WHERE j.id=r.id AND j.state='uncertain' AND j.purpose=$1",&[&purpose])?;
    let Some(job) = job else { return Ok(false) };
    if purpose == RETRY_PROBE && job.generation == 0 {
        finish(c, &job, Outcome::Permanent)?;
        return Ok(true);
    }
    c.execute(
        "INSERT INTO outbox.probe_receipt(job_id) VALUES($1) ON CONFLICT DO NOTHING",
        &[&job.id],
    )?;
    finish(c, &job, Outcome::Accepted)?;
    Ok(true)
}

/// Store the verified receipt and close its live lease in one transaction.
pub fn record_mail_probe(
    c: &mut Client,
    job: &Claim,
    fields: [&str; 5],
    pdf: Option<&[u8]>,
) -> Result<bool, Error> {
    let [mid, state, mail, request, attachment] = fields;
    let mut tx = c.transaction()?;
    if tx.execute("UPDATE outbox.job SET state=CASE WHEN $3 THEN 'done' ELSE 'uncertain' END,
 completed_at=CASE WHEN $3 THEN clock_timestamp() END, error_code=CASE WHEN NOT $3 THEN 'unknown' END,
 lease=NULL,lease_until=NULL WHERE id=$1 AND lease=$2 AND state='running'
 AND purpose LIKE 'lab.mail.%' AND lease_until>clock_timestamp()",
 &[&job.id,&job.lease,&matches!(state,"received"|"sent")])?!=1{return Ok(false)}
    tx.execute("INSERT INTO outbox.mail_probe(job_id,message_id,state,mail_sha256,request_sha256,attachment_sha256)
 VALUES($1,$2,$3,$4,$5,$6)",&[&job.id,&mid,&state,&mail,&request,&attachment])?;
    if let Some(bytes)=pdf && tx.execute("INSERT INTO outbox.preview(job_id,pdf) SELECT job_id,$2 FROM outbox.mail_probe WHERE job_id=$1 AND state='sent' AND attachment_sha256=encode(sha256($2),'hex')",&[&job.id,&bytes])?!=1{return Ok(false)}
    tx.commit()?;
    Ok(true)
}
