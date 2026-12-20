-- Co-author: OpenAI Codex. The source event and purpose identify one logical delivery.
CREATE SCHEMA outbox AUTHORIZATION ppc_migrate;
CREATE TABLE outbox.job (
 id uuid PRIMARY KEY,
 event_id uuid NOT NULL REFERENCES journal.ereignis(event_id),
 purpose text NOT NULL CHECK (purpose ~ '^[a-z][a-z0-9_.]{1,63}$'),
 revision integer NOT NULL CHECK (revision > 0),
 state text NOT NULL DEFAULT 'queued' CHECK (state IN ('queued','running','uncertain','failed','done','expired')),
 attempts integer NOT NULL DEFAULT 0 CHECK (attempts BETWEEN 0 AND 5),
 generation integer NOT NULL DEFAULT 0 CHECK (generation >= 0),
 created_at timestamptz NOT NULL DEFAULT clock_timestamp(),
 next_at timestamptz NOT NULL DEFAULT clock_timestamp(),
 expires_at timestamptz NOT NULL DEFAULT clock_timestamp()+interval '24 hours',
 lease uuid,
 lease_until timestamptz,
 error_code text CHECK (error_code IN ('temporary','permanent','unknown','expired','lease_lost')),
 completed_at timestamptz,
 UNIQUE(event_id,purpose,revision),
 CHECK ((state='running')=(lease IS NOT NULL)),
 CHECK ((state='running')=(lease_until IS NOT NULL)),
 CHECK ((state='done')=(completed_at IS NOT NULL))
);
CREATE INDEX job_due ON outbox.job(purpose,next_at) WHERE state='queued';
CREATE INDEX job_lease ON outbox.job(lease_until) WHERE state='running';
CREATE INDEX job_attention ON outbox.job(state,created_at);
-- Independent receiver for local integration tests. No real partner ever uses this table.
CREATE TABLE outbox.probe_receipt (
 job_id uuid PRIMARY KEY,
 received_at timestamptz NOT NULL DEFAULT clock_timestamp()
);
ALTER TABLE outbox.job OWNER TO ppc_migrate;
ALTER TABLE outbox.probe_receipt OWNER TO ppc_migrate;
REVOKE ALL ON SCHEMA outbox FROM PUBLIC;
REVOKE ALL ON ALL TABLES IN SCHEMA outbox FROM PUBLIC;
GRANT USAGE ON SCHEMA outbox TO ppc_core,ppc_verify;
GRANT SELECT ON outbox.job TO ppc_core,ppc_verify;
GRANT INSERT(id,event_id,purpose,revision),UPDATE(state,attempts,generation,next_at,lease,lease_until,error_code,completed_at) ON outbox.job TO ppc_core;
GRANT SELECT,INSERT ON outbox.probe_receipt TO ppc_core;
