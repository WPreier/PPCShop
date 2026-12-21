-- Co-author: OpenAI Codex. ShopLab product history, separate from the public projection.
CREATE TABLE katalog.lab_revision (
 number text NOT NULL REFERENCES katalog.artikel(artikelnummer),
 revision integer NOT NULL CHECK(revision>0),
 state text NOT NULL CHECK(state IN ('draft','active','locked','archived')),
 data jsonb NOT NULL,
 gross bigint NOT NULL CHECK(gross>0),
 actor text NOT NULL,
 reason text NOT NULL,
 event_id uuid UNIQUE NOT NULL REFERENCES journal.ereignis(event_id),
 created_at timestamptz NOT NULL DEFAULT clock_timestamp(),
 PRIMARY KEY(number,revision)
);
ALTER TABLE katalog.lab_revision OWNER TO ppc_migrate;
REVOKE ALL ON katalog.lab_revision FROM PUBLIC;
GRANT SELECT,INSERT ON katalog.lab_revision TO ppc_core;
