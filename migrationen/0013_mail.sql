-- Co-author: OpenAI Codex. Immutable discard receipts. No message bodies.
CREATE TABLE outbox.mail_probe (
 job_id uuid PRIMARY KEY REFERENCES outbox.job(id),
 message_id text UNIQUE NOT NULL CHECK(message_id ~ '^[A-Za-z0-9_-]{1,100}$'),
 state text NOT NULL CHECK(state IN ('received','sent','blocked','dead','cancelled')),
 mail_sha256 text NOT NULL CHECK(mail_sha256 ~ '^[a-f0-9]{64}$'),
 request_sha256 text NOT NULL CHECK(request_sha256 ~ '^[a-f0-9]{64}$'),
 attachment_sha256 text NOT NULL CHECK(attachment_sha256 ~ '^[a-f0-9]{64}$')
);
ALTER TABLE outbox.mail_probe OWNER TO ppc_migrate;
REVOKE ALL ON outbox.mail_probe FROM PUBLIC;
GRANT SELECT ON outbox.mail_probe TO ppc_core,ppc_verify;
GRANT INSERT ON outbox.mail_probe TO ppc_core;
