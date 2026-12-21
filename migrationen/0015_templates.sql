-- Co-author: OpenAI Codex. Revision 1 is the built-in template or default route.
CREATE TABLE outbox.edition (
 scope text NOT NULL CHECK (scope IN ('invoice','confirmation','correction','withdrawal','K-100042')),
 revision integer NOT NULL CHECK(revision>=2),
 settings jsonb NOT NULL,
 restored_from integer CHECK(restored_from>0 AND restored_from<revision),
 actor text NOT NULL, reason text NOT NULL,
 created_at timestamptz NOT NULL DEFAULT clock_timestamp(),
 event_id uuid NOT NULL UNIQUE REFERENCES journal.ereignis(event_id),
 PRIMARY KEY(scope,revision)
);
CREATE TABLE outbox.paper_sample (
 id uuid PRIMARY KEY REFERENCES journal.ereignis(event_id),
 kind text NOT NULL, revision integer NOT NULL,
 attachment_sha256 text NOT NULL, pdf bytea,
 created_at timestamptz NOT NULL DEFAULT clock_timestamp(),
 printed_at timestamptz, print_event uuid UNIQUE REFERENCES journal.ereignis(event_id),
 CHECK ((printed_at IS NULL)=(print_event IS NULL))
);
ALTER TABLE outbox.edition OWNER TO ppc_migrate;
ALTER TABLE outbox.paper_sample OWNER TO ppc_migrate;
REVOKE ALL ON outbox.edition,outbox.paper_sample FROM PUBLIC;
GRANT SELECT, INSERT ON outbox.edition,outbox.paper_sample TO ppc_core;
GRANT UPDATE(printed_at,print_event,pdf) ON outbox.paper_sample TO ppc_core;
