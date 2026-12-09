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
  "${LAEUFER[@]}" "$PGBIN/pg_ctl" -D "$TMP/daten" -l "$TMP/log" -w \
    -o "-c listen_addresses='' -c unix_socket_directories='$TMP' -c fsync=off" start >/dev/null
  export PPC_TEST_DATABASE_URL="host=$TMP user=postgres dbname=postgres"
fi

cargo test --locked -p ppc-db --test journal_db -- --test-threads=4 "$@"
