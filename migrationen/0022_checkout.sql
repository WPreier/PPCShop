-- Co-author: OpenAI Codex. ShopLab simulation only. No accounting or stock ledger writes.
CREATE TABLE portal.test_order (
 number bigint GENERATED ALWAYS AS IDENTITY PRIMARY KEY,
 customer text NOT NULL,
 handle bytea NOT NULL,
 request_id uuid NOT NULL,
 proof text NOT NULL,
 gross bigint NOT NULL CHECK(gross>0),
 summary jsonb NOT NULL,
 created_at timestamptz NOT NULL DEFAULT clock_timestamp(),
 UNIQUE(handle,request_id)
);
ALTER TABLE portal.test_order OWNER TO ppc_migrate;
CREATE INDEX test_order_customer ON portal.test_order(customer);
GRANT SELECT ON portal.test_order TO ppc_core;

-- Only the definer can join catalog, pricing and customer records.
CREATE FUNCTION portal.checkout(session_key bytea,site text,op text,body jsonb)
RETURNS jsonb LANGUAGE plpgsql SECURITY DEFINER SET search_path=pg_catalog,pg_temp AS $$
DECLARE
 c portal.contact%ROWTYPE;
 d jsonb;
 prices jsonb;
 item jsonb;
 product jsonb;
 bill jsonb;
 ship jsonb;
 lines jsonb:='[]';
 summary_doc jsonb;
 receipt jsonb;
 previous portal.test_order%ROWTYPE;
 available bigint;
 total bigint:=0;
 net_sum bigint:=0;
 qty int;
 sku text;
 fingerprint text;
 nonce uuid;
 order_id bigint;
BEGIN
 IF op NOT IN ('account','quote','place') OR op IS NULL THEN RETURN NULL; END IF;
 IF op='place' THEN
  -- Same customer lock order as admin edits. Serialize lab stock and credit checks.
  PERFORM pg_advisory_xact_lock(701930);
 END IF;
 SELECT * INTO c FROM portal.contact
 WHERE active AND session_hash=session_key AND origin=site AND until_at>clock_timestamp();
 IF NOT FOUND THEN RETURN NULL; END IF;
 SELECT data INTO d FROM katalog.lab_direct WHERE id=c.customer AND revision=c.revision AND state='approved'
 AND NOT EXISTS(SELECT FROM katalog.lab_direct WHERE id=c.customer AND revision>c.revision);
 IF NOT FOUND THEN RETURN NULL; END IF;
 IF op<>'account' AND body->>'customer' IS DISTINCT FROM c.customer THEN RETURN NULL; END IF;
 IF op='place' THEN
  nonce:=(body->>'request')::uuid;
  IF nonce IS NULL THEN RETURN NULL; END IF;
  SELECT * INTO previous FROM portal.test_order WHERE handle=c.handle AND request_id=nonce;
  IF FOUND THEN
   IF previous.proof IS DISTINCT FROM body->>'proof' THEN RETURN jsonb_build_object('error','changed'); END IF;
   RETURN jsonb_build_object('receipt',previous.summary||jsonb_build_object('number','LAB-'||previous.number,'date',previous.created_at));
  END IF;
 END IF;
 SELECT (d->>'limit')::bigint-coalesce(sum(gross),0) INTO available FROM portal.test_order WHERE customer=c.customer;
 IF op<>'account' THEN
  IF jsonb_typeof(body->'items') IS DISTINCT FROM 'array' OR jsonb_array_length(body->'items') NOT BETWEEN 1 AND 50
    OR (body->>'billing') IS NULL OR (body->>'shipping') IS NULL
    OR body->>'billing' !~ '^([0-9]|1[01])$' OR body->>'shipping' !~ '^([0-9]|1[01])$' THEN RETURN NULL; END IF;
  bill:=d->'addresses'->((body->>'billing')::int);
  ship:=d->'addresses'->((body->>'shipping')::int);
  IF bill->>'kind' IS DISTINCT FROM 'billing' OR (ship->>'kind' IS DISTINCT FROM 'shipping' AND ship IS DISTINCT FROM bill)
    OR bill->>'country' IS DISTINCT FROM 'AT' OR ship->>'country' IS DISTINCT FROM 'AT' THEN RETURN jsonb_build_object('error','address'); END IF;
  IF op='place' THEN
   FOR sku IN SELECT DISTINCT e->>'sku' FROM jsonb_array_elements(body->'items') e ORDER BY 1 LOOP
    PERFORM pg_advisory_xact_lock(701926,hashtext(sku));
    PERFORM 1 FROM preis.aktuell WHERE artikelnummer=sku FOR SHARE;
   END LOOP;
  END IF;
 END IF;
 WITH used AS (
  SELECT x->>'sku' AS code,sum((x->>'qty')::int) AS n
  FROM portal.test_order CROSS JOIN LATERAL jsonb_array_elements(summary->'lines') x GROUP BY 1
 ), priced AS (
  SELECT v.number,v.revision,v.data->>'name' AS title,p.version,p.brutto_cent,p.netto_cent,
   (v.data->>'quantity')::int-coalesce(used.n,0) AS stock,
   least((r->>'net')::bigint,round(p.netto_cent::numeric*(10000-(d->>'discount')::int)/10000)::bigint) AS net,
   round(p.gestehung_e4::numeric*(10000+coalesce(a.mindestaufschlag_bp,g.mindestaufschlag_bp))/10000) AS floor_e4
  FROM (SELECT DISTINCT ON(number) * FROM katalog.lab_revision ORDER BY number,revision DESC) v
  JOIN katalog.artikel a ON a.artikelnummer=v.number JOIN katalog.artikelgruppe g ON g.id=a.gruppe_id
  JOIN preis.aktuell p ON p.artikelnummer=v.number LEFT JOIN used ON used.code=v.number
  LEFT JOIN LATERAL jsonb_array_elements(d->'rates') r ON r->>'sku'=v.number
  WHERE v.state='active' AND a.status='aktiv' AND p.bestellbar AND p.ust_bp=2000 AND p.brutto_cent=v.gross
   AND a.hersteller_id=v.data->>'maker' AND a.gruppe_id=v.data->>'group'
 )
 SELECT coalesce(jsonb_object_agg(number,jsonb_build_object('sku',number,'name',title,'revision',revision,'version',version::text,
  'stock',stock,'net',net::text,'gross',(CASE WHEN net=netto_cent THEN brutto_cent ELSE round(net*1.2)::bigint END)::text)),'{}')
 INTO prices FROM priced WHERE net*100::numeric>=floor_e4 AND net>0 AND stock>0;
 IF op='account' THEN
  RETURN jsonb_build_object('prices',prices,'addresses',d->'addresses','available',available::text,'customer',c.customer,
   'history',(SELECT coalesce(jsonb_agg(o.doc ORDER BY o.number DESC),'[]') FROM
    (SELECT number,summary||jsonb_build_object('number','LAB-'||number,'date',created_at) AS doc
     FROM portal.test_order WHERE handle=c.handle ORDER BY number DESC LIMIT 50) o));
 END IF;
 FOR item IN SELECT value FROM jsonb_array_elements(body->'items') ORDER BY value->>'sku' LOOP
  sku:=item->>'sku';
  product:=prices->sku;
  IF product IS NULL OR coalesce(item->>'qty','') !~ '^[1-9][0-9]?$' THEN RETURN jsonb_build_object('error','stock'); END IF;
  qty:=(item->>'qty')::int;
  IF qty>(product->>'stock')::int THEN RETURN jsonb_build_object('error','stock'); END IF;
  prices:=prices-sku;
  total:=total+(product->>'gross')::bigint*qty;
  net_sum:=net_sum+(product->>'net')::bigint*qty;
  lines:=lines||jsonb_build_array((product-'stock')||jsonb_build_object('qty',qty));
 END LOOP;
 IF total>available THEN RETURN jsonb_build_object('error','credit'); END IF;
 summary_doc:=jsonb_build_object('customer',c.customer,'revision',c.revision,'name',d->>'name','billing',bill,'shipping',ship,
  'lines',lines,'net',net_sum::text,'tax',(total-net_sum)::text,'gross',total::text,'terms',d->'terms',
  'early',d->'early','days',d->'days','payment','invoice','currency','EUR');
 fingerprint:=encode(sha256(convert_to(summary_doc::text,'UTF8')),'hex');
 IF op='quote' THEN RETURN jsonb_build_object('quote',summary_doc,'proof',fingerprint); END IF;
 IF body->>'proof' IS DISTINCT FROM fingerprint THEN RETURN jsonb_build_object('error','changed'); END IF;
 PERFORM 1 FROM portal.contact WHERE handle=c.handle AND active AND session_hash=session_key AND origin=site AND until_at>clock_timestamp() FOR UPDATE;
 IF NOT FOUND THEN RETURN NULL; END IF;
 INSERT INTO portal.test_order(customer,handle,request_id,proof,gross,summary)
 VALUES(c.customer,c.handle,nonce,fingerprint,total,summary_doc)
 RETURNING number,summary||jsonb_build_object('number','LAB-'||number,'date',created_at) INTO order_id,receipt;
 RETURN jsonb_build_object('receipt',receipt);
END $$;
ALTER FUNCTION portal.checkout(bytea,text,text,jsonb) OWNER TO ppc_migrate;
REVOKE ALL ON FUNCTION portal.checkout(bytea,text,text,jsonb) FROM PUBLIC;
GRANT EXECUTE ON FUNCTION portal.checkout(bytea,text,text,jsonb) TO ppc_portal;
