-- Co-author: OpenAI Codex. ShopLab only. No privileges on admin or journal.
DO $$ BEGIN
 IF NOT EXISTS (SELECT FROM pg_roles WHERE rolname='ppc_portal') THEN
  BEGIN CREATE ROLE ppc_portal NOLOGIN;
  EXCEPTION WHEN duplicate_object OR unique_violation THEN NULL;
  END;
 END IF;
END $$;
CREATE SCHEMA portal AUTHORIZATION ppc_migrate;
CREATE TABLE portal.contact (
 customer text NOT NULL,
 revision int NOT NULL,
 email text NOT NULL,
 display_name text NOT NULL,
 handle bytea NOT NULL UNIQUE,
 active boolean NOT NULL DEFAULT true,
 invite bytea UNIQUE, expires timestamptz,
 credential bytea UNIQUE, cose bytea, counter bigint NOT NULL DEFAULT 0,
 session_hash bytea UNIQUE, until_at timestamptz, origin text,
 PRIMARY KEY(customer,email),
 FOREIGN KEY(customer,revision) REFERENCES katalog.lab_direct(id,revision)
);
ALTER TABLE portal.contact OWNER TO ppc_migrate;
GRANT USAGE ON SCHEMA portal TO ppc_core,ppc_portal;
GRANT INSERT,SELECT,UPDATE ON portal.contact TO ppc_core;
GRANT SELECT, UPDATE(invite,expires,credential,cose,counter,session_hash,until_at,origin) ON portal.contact TO ppc_portal;
