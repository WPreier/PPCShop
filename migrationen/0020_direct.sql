-- Co-author: OpenAI Codex. New customers need no legacy number.
ALTER TABLE katalog.customer_ref ALTER COLUMN external_ref DROP NOT NULL;
CREATE TABLE katalog.lab_direct(
 id text NOT NULL REFERENCES katalog.customer_ref(id),
 revision integer NOT NULL CHECK(revision>0),
 state text NOT NULL CHECK(state IN ('draft','locked','approved')),
 data jsonb NOT NULL,
 actor text NOT NULL,
 reason text NOT NULL,
 event_id uuid UNIQUE NOT NULL REFERENCES journal.ereignis(event_id),
 created_at timestamptz NOT NULL DEFAULT clock_timestamp(),
 PRIMARY KEY(id,revision)
);
ALTER TABLE katalog.lab_direct OWNER TO ppc_migrate;
GRANT INSERT,SELECT ON katalog.lab_direct TO ppc_core;
