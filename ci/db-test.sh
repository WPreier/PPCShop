#!/usr/bin/env bash
# Co-author: OpenAI Codex
# Database tests against a fresh, temporary PostgreSQL instance.
#
# PPC_TEST_DATABASE_URL is already set (e.g. B. The CI service) is taken from this instance.
# Otherwise, the script with initdb creates a throw-away instance (only Unix socket, not TCP),
# executes the tests and deletes them again. Independent of GitHub (ShopPlan ADR-26): runs on every
# Linux with PostgreSQL from 16.
set -euo pipefail
cd "$(dirname "$0")/.."

export PPC_DB_PFLICHT=1

if [[ -z "${PPC_TEST_DATABASE_URL:-}" ]]; then
  PGBIN="${PGBIN:-$(ls -d /usr/lib/postgresql/*/bin 2>/dev/null | sort -V | tail -1)}"
  [[ -x "$PGBIN/initdb" ]] || PGBIN="$(dirname "$(command -v initdb)")"
  TMP="$(mktemp -d)"
  LAEUFER=()
  if [[ "$(id -u)" == 0 ]]; then
    # initdb denied root; as nobody run.
    chown -R nobody "$TMP"
    LAEUFER=(runuser -u nobody --)
  fi
  aufraeumen() {
    "${LAEUFER[@]}" "$PGBIN/pg_ctl" -D "$TMP/daten" -m immediate stop >/dev/null 2>&1 || true
    rm -rf "$TMP"
  }
  trap aufraeumen EXIT
  "${LAEUFER[@]}" "$PGBIN/initdb" -D "$TMP/daten" -U postgres -A trust -E UTF8 --locale=C.UTF-8 >/dev/null
  # TLS für die Verbindungstests: nur 127.0.0.1, Test-CA aus ci/tls-zertifikate.sh.
  ci/tls-zertifikate.sh "$TMP/tls" >/dev/null
  [[ -n "${LAEUFER[*]}" ]] && chown -R nobody "$TMP/tls"
  PORT=$((20000 + RANDOM % 20000))
  "${LAEUFER[@]}" "$PGBIN/pg_ctl" -D "$TMP/daten" -l "$TMP/log" -w \
    -o "-c listen_addresses=127.0.0.1 -p $PORT -c unix_socket_directories='$TMP' -c fsync=off \
        -c ssl=on -c ssl_cert_file=$TMP/tls/server.pem -c ssl_key_file=$TMP/tls/server.key \
        -c ssl_min_protocol_version=TLSv1.3" start >/dev/null
  echo "hostssl all all 127.0.0.1/32 trust" >> "$TMP/daten/pg_hba.conf"
  "${LAEUFER[@]}" "$PGBIN/pg_ctl" -D "$TMP/daten" reload >/dev/null
  export PPC_TEST_DATABASE_URL="host=$TMP port=$PORT user=postgres dbname=postgres"
  export PPC_TEST_TLS_URL="host=localhost port=$PORT user=postgres dbname=postgres"
  export PPC_TEST_TLS_CA="$TMP/tls/ca.pem"
  export PPC_TEST_TLS_FREMD_CA="$TMP/tls/fremd-ca.pem"
  # PostgreSQL before 18 knows only one curve (ssl_ecdh_curve): no ML-KEM possible.
  export PPC_TEST_TLS_ERWARTET="${PPC_TEST_TLS_ERWARTET:-klassisch}"
fi

cargo test --locked -p ppc-db --test journal_db --test tls_db -- --show-output --test-threads=4 "$@"
cargo test --locked -p ppc-ledger --test siegel_db -- --test-threads=4 "$@"
cargo test --locked -p ppc-katalog --test katalog_db -- --test-threads=4 --nocapture "$@"
cargo test --locked -p ppc-lager --test lager_db -- --test-threads=4 "$@"
cargo test --locked -p ppc-aufgabe --test ticket_db -- --test-threads=4 "$@"
cargo test --locked -p ppc-kunde --test kunde_db -- --test-threads=4 "$@"
cargo test --locked -p ppc-auftrag --test auftrag_db -- --test-threads=4 "$@"
cargo test --locked -p ppc-docgen --test belege_db -- --test-threads=4 "$@"
cargo test --locked -p ppc-admin --test admin_db -- --test-threads=4 "$@"

# Smoke test of the programs (only with the disposable instance over the Unix socket): migrate
# ppc-core → book → journal-export → ppc-verify chain → seal → ppc-verify seal.
if [[ -n "${TMP:-}" ]]; then
  "${LAEUFER[@]}" "$PGBIN/createdb" -h "$TMP" -p "$PORT" -U postgres ppc_rauch
  export PPC_DATABASE_URL="host=$TMP port=$PORT user=postgres dbname=ppc_rauch"
  cargo run --locked -q -p ppc-core -- migrieren
  cargo run --locked -q -p ppc-core -- migrieren | grep "angewendet \[\]" >/dev/null
  # First access to the admin API needs an interactive console (0.8.13 and later), so a script is refused.
  if cargo run --locked -q -p ppc-admin -- bootstrap wolfgang "Rauchtest" </dev/null >/dev/null 2>&1; then
    echo "ppc-admin bootstrap ohne Konsole angenommen" >&2; exit 1
  fi
  cargo run --locked -q -p ppc-admin -- --version
  psql -h "$TMP" -p "$PORT" -U postgres -d ppc_rauch -q -v ON_ERROR_STOP=1 -c \
    "SET ROLE ppc_core; SELECT * FROM journal.buchen(gen_random_uuid(), 'KUNDE_ANGELEGT', 1::smallint, current_date, 'rauchtest', convert_to('{\"kunde\":\"K-1\"}', 'UTF8'));" >/dev/null
  cargo run --locked -q -p ppc-core -- journal-export > "$TMP/journal.jsonl"
  cargo run --locked -q -p ppc-verify -- kette "$TMP/journal.jsonl"
  # Seal: Create key, seal, check without shop (JOU-05).
  cargo run --locked -q -p ppc-signer -- schluessel-erzeugen journal-rauch journal "$TMP/schluessel"
  PPC_SIGNER_SCHLUESSEL="$TMP/schluessel/journal-rauch.geheim.json" PPC_SIGNER_ZUSTAND="$TMP/signer" \
    cargo run --locked -q -p ppc-ledger -- siegeln "$TMP/seal"
  cargo run --locked -q -p ppc-verify -- siegel "$TMP/seal" "$TMP/journal.jsonl" \
    "$TMP/schluessel/journal-rauch.oeffentlich.json"
  # Täglicher Lauf (betrieb/siegel-taeglich.sh) gegen ein lokales Repository als
  # Ersatz für ppcshop-seal: zweimal, damit Nachholen und Wiederholung geprüft sind.
  cargo build --locked -q -p ppc-ledger
  git init -q --bare -b main "$TMP/siegel-server.git"
  git clone -q "$TMP/siegel-server.git" "$TMP/siegel-repo" 2>/dev/null
  git -C "$TMP/siegel-repo" -c user.name=rauch -c user.email=rauch@invalid \
    commit -q --allow-empty -m "Start"
  git -C "$TMP/siegel-repo" push -q origin HEAD:main
  git -C "$TMP/siegel-repo" config user.name "PPCShop Siegel"
  git -C "$TMP/siegel-repo" config user.email "siegel@invalid"
  for _ in 1 2; do
    PPC_SIEGEL_REPO="$TMP/siegel-repo" PPC_LEDGER="$PWD/target/debug/ppc-ledger" \
      PPC_SIGNER_SCHLUESSEL="$TMP/schluessel/journal-rauch.geheim.json" PPC_SIGNER_ZUSTAND="$TMP/signer" \
      betrieb/siegel-taeglich.sh
  done
  n="$(psql -h "$TMP" -p "$PORT" -U postgres -d ppc_rauch -tA -c \
    "SELECT count(*) FROM journal.export WHERE art = 'siegel_repo'")"
  [[ "$n" == 2 ]] || { echo "erwartet 2 Veröffentlichungen, gefunden $n" >&2; exit 1; }
  grep -q 'seal/seal-000002.json' "$TMP/siegel-repo/index.html"
  git -C "$TMP/siegel-repo" ls-files --error-unmatch index.en.html index.fr.html >/dev/null
  git -C "$TMP/siegel-server.git" log --oneline main | grep "Siegel " >/dev/null
  cargo run --locked -q -p ppc-core -- journal-export > "$TMP/journal.jsonl"
  cargo run --locked -q -p ppc-verify -- siegel "$TMP/siegel-repo/seal" "$TMP/journal.jsonl" \
    "$TMP/schluessel/journal-rauch.oeffentlich.json"
  # Pricelist (A-25): ppc-feed reads (0 = taken over, 3 = discarded), ppc-core calculates.
  psql -h "$TMP" -p "$PORT" -U postgres -d ppc_rauch -q -v ON_ERROR_STOP=1 -c \
    "INSERT INTO einkauf.lieferant (id, name, format) VALUES ('rauch', 'Rauchtest',
       '{\"spalten\": {\"haendlernummer\": \"Nr\", \"ek_netto\": \"EK\", \"bestand\": \"Lager\"}}')"
  printf 'Nr;EK;Lager\nR-1;10,00;3\nR-2;20,50;0\n' > "$TMP/liste.csv"
  cargo run --locked -q -p ppc-katalog --bin ppc-feed -- einlesen rauch "$TMP/liste.csv"
  printf 'Nr;EK;Lager\nR-1;10,00;-3\n' > "$TMP/kaputt.csv"
  rc=0; cargo run --locked -q -p ppc-katalog --bin ppc-feed -- einlesen rauch "$TMP/kaputt.csv" || rc=$?
  [[ "$rc" == 3 ]] || { echo "kaputte Preisliste: erwartet Exit 3, bekommen $rc" >&2; exit 1; }
  cargo run --locked -q -p ppc-core -- preise-berechnen rauch
  cargo run --locked -q -p ppc-core -- preisfristen
  cargo run --locked -q -p ppc-core -- reservierungen-ablaufen
  cargo run --locked -q -p ppc-core -- bestellungen-ablaufen
  cargo run --locked -q -p ppc-core -- nachweise-pruefen
  cargo run --locked -q -p ppc-core -- offene-punkte
  cargo run --locked -q -p ppc-core -- aufgabentypen | grep "Mindestlager unterschritten" >/dev/null
  # Output language: PPC_LANG=en changes the messages, never the exported journal.
  PPC_LANG=en cargo run --locked -q -p ppc-core -- journal-export > "$TMP/journal-en.jsonl" 2> "$TMP/meldung-en"
  grep -q "events exported" "$TMP/meldung-en"
  cargo run --locked -q -p ppc-core -- journal-export 2>/dev/null | cmp - "$TMP/journal-en.jsonl"
  cargo run --locked -q -p ppc-core -- journal-export > "$TMP/journal.jsonl"
  cargo run --locked -q -p ppc-verify -- kette "$TMP/journal.jsonl"
  echo "Rauchtest ppc-core/ppc-signer/ppc-ledger/ppc-verify/siegel-taeglich/ppc-feed: in Ordnung"
fi
