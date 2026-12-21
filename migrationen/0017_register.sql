-- Co-author: OpenAI Codex. Stable business numbers independent of display names.
CREATE TABLE katalog.number_register(
 code text PRIMARY KEY, kind text NOT NULL CHECK(kind IN ('maker','supplier','group','customer','article')),
 source_key text NOT NULL, created_at timestamptz NOT NULL DEFAULT clock_timestamp(),
 UNIQUE(kind,source_key)
);
CREATE TABLE katalog.customer_ref(id text PRIMARY KEY, external_ref text UNIQUE NOT NULL CHECK(length(external_ref) BETWEEN 1 AND 100));
CREATE SEQUENCE katalog.master_seq START 10001;
CREATE SEQUENCE katalog.article_seq MAXVALUE 999999;
ALTER SEQUENCE katalog.master_seq OWNER TO ppc_migrate;
ALTER SEQUENCE katalog.article_seq OWNER TO ppc_migrate;
ALTER TABLE katalog.number_register OWNER TO ppc_migrate;
ALTER TABLE katalog.customer_ref OWNER TO ppc_migrate;
GRANT SELECT,INSERT ON katalog.customer_ref,katalog.number_register TO ppc_core;
GRANT USAGE ON SEQUENCE katalog.master_seq,katalog.article_seq TO ppc_core;
CREATE FUNCTION katalog.next_code(k text) RETURNS text LANGUAGE plpgsql AS $$
DECLARE n text; prefix text;
BEGIN
 prefix:=CASE k WHEN 'maker' THEN 'h-' WHEN 'group' THEN 'w-' WHEN 'supplier' THEN 'l-' WHEN 'customer' THEN 'k-' WHEN 'article' THEN 'A-' END;
 IF prefix IS NULL THEN RAISE EXCEPTION 'Unknown type'; END IF;
 LOOP
  n:=prefix||CASE WHEN k='article' THEN lpad(nextval('katalog.article_seq')::text,6,'0') ELSE nextval('katalog.master_seq')::text END;
  EXIT WHEN NOT EXISTS(SELECT FROM katalog.number_register WHERE code=n OR (kind=k AND source_key=n));
 END LOOP;
 RETURN n;
END $$;
CREATE FUNCTION katalog.track_number() RETURNS trigger LANGUAGE plpgsql AS $$
DECLARE ref text; n text;
BEGIN
 ref:=to_jsonb(NEW)->>TG_ARGV[1];
 IF TG_OP='UPDATE' THEN
   IF ref IS DISTINCT FROM (to_jsonb(OLD)->>TG_ARGV[1]) THEN RAISE EXCEPTION 'Immutable key'; END IF;
   RETURN NEW;
 END IF;
 n:=CASE WHEN TG_ARGV[0]='article' OR ref ~ '^[hwlk]-[0-9]+$' AND left(ref,1)=CASE TG_ARGV[0] WHEN 'maker' THEN 'h' WHEN 'group' THEN 'w' WHEN 'supplier' THEN 'l' WHEN 'customer' THEN 'k' END AND NOT EXISTS(SELECT FROM katalog.number_register WHERE code=ref) THEN ref ELSE katalog.next_code(TG_ARGV[0]) END;
 INSERT INTO katalog.number_register VALUES(n,TG_ARGV[0],ref);
 RETURN NEW;
END $$;
INSERT INTO katalog.number_register(code,kind,source_key) SELECT artikelnummer,'article',artikelnummer FROM katalog.artikel;
INSERT INTO katalog.number_register(code,kind,source_key) SELECT katalog.next_code('maker'),'maker',id FROM katalog.hersteller ORDER BY id;
CREATE TRIGGER track_number AFTER INSERT OR UPDATE OF id ON katalog.hersteller FOR EACH ROW EXECUTE FUNCTION katalog.track_number('maker','id');
INSERT INTO katalog.number_register(code,kind,source_key) SELECT katalog.next_code('group'),'group',id FROM katalog.artikelgruppe ORDER BY id;
CREATE TRIGGER track_number AFTER INSERT OR UPDATE OF id ON katalog.artikelgruppe FOR EACH ROW EXECUTE FUNCTION katalog.track_number('group','id');
INSERT INTO katalog.number_register(code,kind,source_key) SELECT katalog.next_code('supplier'),'supplier',id FROM einkauf.lieferant ORDER BY id;
CREATE TRIGGER track_number AFTER INSERT OR UPDATE OF id ON einkauf.lieferant FOR EACH ROW EXECUTE FUNCTION katalog.track_number('supplier','id');
INSERT INTO katalog.number_register(code,kind,source_key) SELECT katalog.next_code('customer'),'customer',id FROM katalog.customer_ref ORDER BY id;
CREATE TRIGGER track_number AFTER INSERT OR UPDATE OF id ON katalog.customer_ref FOR EACH ROW EXECUTE FUNCTION katalog.track_number('customer','id');
CREATE TRIGGER track_number AFTER INSERT OR UPDATE OF artikelnummer ON katalog.artikel FOR EACH ROW EXECUTE FUNCTION katalog.track_number('article','artikelnummer');

CREATE TABLE katalog.group_parent(
 child text REFERENCES katalog.artikelgruppe(id), parent text REFERENCES katalog.artikelgruppe(id),
 main boolean NOT NULL, PRIMARY KEY(child,parent), CHECK(child<>parent)
);
CREATE UNIQUE INDEX one_main_parent ON katalog.group_parent(child) WHERE main;
CREATE TABLE katalog.extra_group(
 sku text REFERENCES katalog.artikel(artikelnummer), group_id text REFERENCES katalog.artikelgruppe(id),
 PRIMARY KEY(sku,group_id)
);
ALTER TABLE katalog.group_parent OWNER TO ppc_migrate;
ALTER TABLE katalog.extra_group OWNER TO ppc_migrate;
GRANT SELECT,INSERT,DELETE ON katalog.group_parent,katalog.extra_group TO ppc_core;
CREATE FUNCTION katalog.avoid_cycle() RETURNS trigger LANGUAGE plpgsql AS $$
BEGIN
 PERFORM pg_advisory_xact_lock(701927);
 IF EXISTS(WITH RECURSIVE up(id) AS (
 SELECT NEW.parent UNION SELECT p.parent FROM up JOIN katalog.group_parent p ON p.child=up.id
 ) SELECT FROM up WHERE id=NEW.child) THEN RAISE EXCEPTION 'Group cycle'; END IF;
 RETURN NEW;
END $$;
CREATE TRIGGER check_cycle BEFORE INSERT OR UPDATE ON katalog.group_parent FOR EACH ROW EXECUTE FUNCTION katalog.avoid_cycle();
CREATE VIEW katalog.paths AS WITH RECURSIVE tree(id,path) AS (
 SELECT id,name FROM katalog.artikelgruppe g WHERE NOT EXISTS(SELECT FROM katalog.group_parent WHERE child=g.id AND main)
 UNION ALL SELECT g.id,t.path||' › '||g.name FROM tree t JOIN katalog.group_parent p ON p.parent=t.id AND p.main JOIN katalog.artikelgruppe g ON g.id=p.child
) SELECT * FROM tree;
GRANT SELECT ON katalog.paths TO ppc_core;
