#!/usr/bin/env bash
# Ticket client and receiver against the ShopTest simulator ticket-sim (ShopPlan Ch. 11, Ch. 48
# §2.3, RF-30, RF-33, RAU-13).
#
# 1. Scenarios with faults: crates/ppc-aufgabe/tests/ticket_sim.rs
# 2. The programs together: ppc-core tickets-senden, tickets-empfangen (role ppc_ticket) and the
#    signed notifications of the simulator.
#
# SHOPTEST points to a clone of WPreier/ShopTest (default: ../shoptest).
set -euo pipefail
cd "$(dirname "$0")/.."
SHOPTEST="${SHOPTEST:-$PWD/../shoptest}"
[[ -f "$SHOPTEST/sim/ticket/Cargo.toml" ]] || { echo "ShopTest mit ticket-sim fehlt: SHOPTEST=$SHOPTEST" >&2; exit 2; }

PGBIN="${PGBIN:-$(ls -d /usr/lib/postgresql/*/bin 2>/dev/null | sort -V | tail -1)}"
[[ -x "$PGBIN/initdb" ]] || PGBIN="$(dirname "$(command -v initdb)")"
TMP="$(mktemp -d)"
LAEUFER=()
if [[ "$(id -u)" == 0 ]]; then chown -R nobody "$TMP"; LAEUFER=(runuser -u nobody --); fi
PIDS=()
aufraeumen() {
  for p in "${PIDS[@]}"; do kill "$p" 2>/dev/null || true; done
  "${LAEUFER[@]}" "$PGBIN/pg_ctl" -D "$TMP/daten" -m immediate stop >/dev/null 2>&1 || true
  rm -rf "$TMP"
}
trap aufraeumen EXIT

cargo build --locked -q --manifest-path "$SHOPTEST/Cargo.toml" -p ticket-sim
cargo build --locked -q -p ppc-core
CORE="$PWD/target/debug/ppc-core"

PORT=$((20000 + RANDOM % 20000)); SIM="http://127.0.0.1:$((PORT + 1))"; HOOK=$((PORT + 2))
"${LAEUFER[@]}" "$PGBIN/initdb" -D "$TMP/daten" -U postgres -A trust -E UTF8 --locale=C.UTF-8 >/dev/null
"${LAEUFER[@]}" "$PGBIN/pg_ctl" -D "$TMP/daten" -l "$TMP/log" -w \
  -o "-c listen_addresses='' -p $PORT -c unix_socket_directories='$TMP' -c fsync=off" start >/dev/null
zufall() { head -c 32 /dev/urandom | od -An -tx1 | tr -d ' \n'; }
HIN="$(zufall)"; ZURUECK="$(zufall)"
TICKETSIM_ADRESSE="${SIM#http://}" TICKETSIM_GEHEIMNIS="$HIN" \
  TICKETSIM_WEBHOOK_URL="http://127.0.0.1:$HOOK/hooks/tickets" TICKETSIM_WEBHOOK_GEHEIMNIS="$ZURUECK" \
  "$SHOPTEST/target/debug/ticket-sim" 2>"$TMP/sim.log" & PIDS+=($!)
for _ in $(seq 50); do curl -sf "$SIM/steuer/tickets" >/dev/null && break; sleep 0.1; done
steuer() { curl -sf -H 'content-type: application/json' -d "$2" "$SIM/steuer/$1"; }
# The scenarios make more calls per minute than one shop.
steuer limit '{"je_minute":100000}'

PPC_DB_PFLICHT=1 PPC_TEST_DATABASE_URL="host=$TMP port=$PORT user=postgres dbname=postgres" \
  PPC_TICKETSIM_URL="$SIM" PPC_TICKETSIM_GEHEIMNIS="$HIN" \
  cargo test --locked -p ppc-aufgabe --test ticket_sim -- --test-threads=1

# --- The programs together
"${LAEUFER[@]}" "$PGBIN/createdb" -h "$TMP" -p "$PORT" -U postgres ppc_ticket
export PPC_DATABASE_URL="host=$TMP port=$PORT user=postgres dbname=ppc_ticket"
q() { psql -h "$TMP" -p "$PORT" -U postgres -d ppc_ticket -qtA -v ON_ERROR_STOP=1 -c "$1"; }
gleich() { [[ "$1" == "$2" ]] || { echo "erwartet '$2', bekommen '$1'" >&2; cat "$TMP"/*.log >&2; exit 1; }; }
"$CORE" migrieren >/dev/null
printf '%s\n' "$HIN" > "$TMP/hin"; printf '%s\n' "$ZURUECK" > "$TMP/zurueck"
export PPC_TICKET_URL="$SIM" PPC_TICKET_GEHEIMNIS="$TMP/hin" PPC_TICKET_KUNDE=PPC-1
"$CORE" ticketsystem-pruefen
if PPC_TICKET_GEHEIMNIS="$TMP/zurueck" "$CORE" ticketsystem-pruefen 2>/dev/null; then
  echo "falscher Schlüssel angenommen" >&2; exit 1
fi
if PPC_TICKET_WEBHOOK_GEHEIMNIS="$TMP/hin" "$CORE" tickets-empfangen 2>/dev/null; then
  echo "gleicher Schlüssel für beide Richtungen angenommen" >&2; exit 1
fi
# The receiver runs only with its own role.
q "ALTER ROLE ppc_ticket LOGIN"
PPC_DATABASE_URL="host=$TMP port=$PORT user=ppc_ticket dbname=ppc_ticket" \
  PPC_TICKET_WEBHOOK_GEHEIMNIS="$TMP/zurueck" PPC_TICKET_ADRESSE="127.0.0.1:$HOOK" \
  "$CORE" tickets-empfangen 2>"$TMP/empfang.log" & PIDS+=($!)
for _ in $(seq 50); do [[ -s "$TMP/empfang.log" ]] && break; sleep 0.1; done

OP=OP-2040-000001
q "INSERT INTO aufgabe.punkt (nummer, typ, bezug, satz, prioritaet, admin_stufe, angelegt, geaendert, event_id)
   VALUES ('$OP', 'kein_lieferant', 'BESTELLUNG:B-77', 'Kein Lieferant für B-77', 'dringend', 2, now(), now(), gen_random_uuid())"
"$CORE" tickets-senden
ID="$(q "SELECT it_ticket_id FROM aufgabe.punkt")"
"$CORE" offene-punkte | grep -F "IT-Ticket $ID (offen) https://" >/dev/null
# A question arrives signed, twice, and is stored once.
steuer rueckfrage "{\"ticket_id\":\"$ID\",\"text\":\"Welche\nMenge?\"}"
steuer ausliefern '{"alle":true}' | grep -q 204
steuer ausliefern '{"alle":true}' | grep -q 204
gleich "$(q "SELECT count(*) FROM aufgabe.ticket_meldung WHERE event = 'ticket.antwort'")" 1
"$CORE" tickets-senden
"$CORE" offene-punkte | grep -F "Rückfrage: Welche Menge?" >/dev/null
# Closed there without a decision here: the notification leads to a follow-up ticket.
steuer ticket "{\"ticket_id\":\"$ID\",\"handlung\":\"fertig\"}"
steuer archivlauf '{}' >/dev/null
steuer ausliefern '{"alle":true}' >/dev/null
"$CORE" tickets-senden
gleich "$(q "SELECT string_agg(shop_ref || '=' || status, ' ' ORDER BY generation) FROM aufgabe.ticket")" \
  "$OP=geschlossen $OP.2=offen"
# A wrong signature is refused.
gleich "$(curl -s -o /dev/null -w '%{http_code}' -d '{}' "http://127.0.0.1:$HOOK/hooks/tickets")" 401
echo "Tickettest (Anlegen, Schließen, Folgeticket, Rückfrage, Störungen): in Ordnung"
