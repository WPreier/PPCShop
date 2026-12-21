-- Co-author: OpenAI Codex. ShopLab-only staged snapshots. No logins or ledger postings.
CREATE TABLE katalog.lab_customer_batch (
 digest text PRIMARY KEY CHECK (digest ~ '^[0-9a-f]{64}$'),
 source text NOT NULL,
 summary jsonb NOT NULL,
 mapping jsonb NOT NULL,
 event_id uuid UNIQUE NOT NULL REFERENCES journal.ereignis(event_id),
 created_at timestamptz NOT NULL DEFAULT clock_timestamp()
);
CREATE TABLE katalog.lab_customer (
 id text PRIMARY KEY REFERENCES katalog.customer_ref(id),
 digest text NOT NULL REFERENCES katalog.lab_customer_batch(digest),
 snapshot jsonb NOT NULL
);
ALTER TABLE katalog.lab_customer_batch OWNER TO ppc_migrate;
ALTER TABLE katalog.lab_customer OWNER TO ppc_migrate;
GRANT SELECT,INSERT ON katalog.lab_customer_batch,katalog.lab_customer TO ppc_core;
