#!/usr/bin/env bash
# Datenbanktests gegen eine frische, temporäre PostgreSQL-Instanz.
#
# Ist PPC_TEST_DATABASE_URL schon gesetzt (z. B. Dienst in der CI), wird diese
# Instanz genommen. Sonst legt das Skript mit initdb eine Wegwerf-Instanz an
# (nur Unix-Socket, kein TCP), führt die Tests aus und löscht sie wieder.
# Unabhängig von GitHub (ShopPlan ADR-26): läuft auf jedem Linux mit PostgreSQL ab 16.
set -euo pipefail
cd "$(dirname "$0")/.."

export PPC_DB_PFLICHT=1

if [[ -z "${PPC_TEST_DATABASE_URL:-}" ]]; then
  PGBIN="${PGBIN:-$(ls -d /usr/lib/postgresql/*/bin 2>/dev/null | sort -V | tail -1)}"
  [[ -x "$PGBIN/initdb" ]] || PGBIN="$(dirname "$(command -v initdb)")"
  TMP="$(mktemp -d)"
  LAEUFER=()
  if [[ "$(id -u)" == 0 ]]; then
    # initdb verweigert root; als nobody ausführen.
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
  # PostgreSQL vor 18 kennt nur eine Kurve (ssl_ecdh_curve): kein ML-KEM möglich.
  export PPC_TEST_TLS_ERWARTET="${PPC_TEST_TLS_ERWARTET:-klassisch}"
fi

cargo test --locked -p ppc-db --test journal_db --test tls_db -- --test-threads=4 "$@"
