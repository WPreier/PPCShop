-- Co-author: OpenAI Codex. Temporary samples only, never customer documents.
CREATE TABLE outbox.preview (
 job_id uuid PRIMARY KEY REFERENCES outbox.mail_probe(job_id),
 pdf bytea NOT NULL CHECK(octet_length(pdf) BETWEEN 5 AND 7864320 AND substring(pdf from 1 for 5) = convert_to('%PDF-', 'UTF8')),
 expires_at timestamptz NOT NULL DEFAULT clock_timestamp()+interval '24 hours'
);
CREATE INDEX preview_expiry ON outbox.preview(expires_at);
ALTER TABLE outbox.preview OWNER TO ppc_migrate;
REVOKE ALL ON outbox.preview FROM PUBLIC;
GRANT SELECT, DELETE ON outbox.preview TO ppc_core;
GRANT INSERT(job_id,pdf) ON outbox.preview TO ppc_core;
