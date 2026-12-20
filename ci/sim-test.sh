#!/usr/bin/env bash
# Co-author: OpenAI Codex
# Acceptance test of the seal run against the ShopTest simulators (provisional opposite side):
#   signier-sim (Signier-VM, protocol v1), tsa-sim (RFC 3161), worm-sim (S3 Object Lock).
#
# Procedure: fresh PostgreSQL instance → migrate → book → sail over the
# entfernten Signierdienst → zeitstempeln → worm-ablegen → ppc-verify siegel;
# dazu eine Rechnung erzeugen und mit ihren E-Rechnungen ins WORM legen (BEL-02)
# mit dem öffentlichen Schlüssel des Simulators (zweite, unabhängige Umsetzung).
# Danach Störungen: falsche Signatur, fremder TSA-Schlüssel, vergessene WORM-Sperre
# müssen jeweils erkannt werden.
#
# SHOPTEST points to a clone of WPreier/ShopTest (default: ../shoptest).
set -euo pipefail
cd "$(dirname "$0")/.."
SHOPTEST="${SHOPTEST:-$PWD/../shoptest}"
[[ -f "$SHOPTEST/sim/signier/Cargo.toml" ]] || { echo "ShopTest fehlt: SHOPTEST=$SHOPTEST" >&2; exit 2; }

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

cargo build --locked -q --manifest-path "$SHOPTEST/Cargo.toml" -p tsa-sim -p worm-sim -p signier-sim
cargo build --locked -q -p ppc-core -p ppc-ledger -p ppc-verify
cargo build --locked -q -p ppc-docgen --examples
SIM="$SHOPTEST/target/debug"; BIN="$PWD/target/debug"

B=$((20000 + RANDOM % 20000))
PORT=$B; TSA=$((B + 1)); WORM=$((B + 2)); SIGN=$((B + 3))
"${LAEUFER[@]}" "$PGBIN/initdb" -D "$TMP/daten" -U postgres -A trust -E UTF8 --locale=C.UTF-8 >/dev/null
"${LAEUFER[@]}" "$PGBIN/pg_ctl" -D "$TMP/daten" -l "$TMP/log" -w \
  -o "-c listen_addresses='' -p $PORT -c unix_socket_directories='$TMP' -c fsync=off" start >/dev/null
"${LAEUFER[@]}" "$PGBIN/createdb" -h "$TMP" -p "$PORT" -U postgres ppc_sim
export PPC_DATABASE_URL="host=$TMP port=$PORT user=postgres dbname=ppc_sim"

GEHEIM="$(head -c 32 /dev/urandom | od -An -tx1 | tr -d ' \n')"
WGEHEIM="worm-geheimnis-$(head -c 8 /dev/urandom | od -An -tx1 | tr -d ' \n')"
STEUER="steuer-$RANDOM$RANDOM"
SIGNIERSIM_ADRESSE="127.0.0.1:$SIGN" SIGNIERSIM_SCHLUESSEL_ID=journal-sim-1 \
  SIGNIERSIM_CLIENT="ppc-ledger:$GEHEIM" SIGNIERSIM_OEFFENTLICH_DATEI="$TMP/journal-sim-1.oeffentlich.json" \
  SIGNIERSIM_STEUER_TOKEN="$STEUER" "$SIM/signier-sim" 2>"$TMP/signier.log" & PIDS+=($!)
TSASIM_ADRESSE="127.0.0.1:$TSA" TSASIM_ANKER_DATEI="$TMP/tsa-anker.pem" TSASIM_STEUER_TOKEN="$STEUER" \
  "$SIM/tsa-sim" 2>"$TMP/tsa.log" & PIDS+=($!)
WORMSIM_ADRESSE="127.0.0.1:$WORM" WORMSIM_ZUGANG="ppc-worm:$WGEHEIM" WORMSIM_BUCKET=ppc-siegel \
  WORMSIM_STEUER_TOKEN="$STEUER" "$SIM/worm-sim" 2>"$TMP/worm.log" & PIDS+=($!)
for _ in $(seq 50); do
  [[ -s "$TMP/tsa-anker.pem" && -s "$TMP/journal-sim-1.oeffentlich.json" ]] \
    && curl -sf "http://127.0.0.1:$SIGN/v1/gesund" >/dev/null && break
  sleep 0.1
done
printf '%s' "$GEHEIM" > "$TMP/signer.geheim"; printf '%s' "$WGEHEIM" > "$TMP/worm.geheim"

export PPC_SIGNER_URL="http://127.0.0.1:$SIGN" PPC_SIGNER_CLIENT=ppc-ledger \
  PPC_SIGNER_GEHEIMNIS="$TMP/signer.geheim" PPC_SIGNER_OEFFENTLICH="$TMP/journal-sim-1.oeffentlich.json"
export PPC_TSA_URL="http://127.0.0.1:$TSA/tsa" PPC_TSA_ANKER="$TMP/tsa-anker.pem"
export PPC_WORM_ENDPUNKT="http://127.0.0.1:$WORM" PPC_WORM_BUCKET=ppc-siegel \
  PPC_WORM_SCHLUESSEL_ID=ppc-worm PPC_WORM_GEHEIMNIS="$TMP/worm.geheim"
steuer() { curl -sf -H "x-steuer-token: $STEUER" -H 'content-type: application/json' -d "$2" "$1" >/dev/null; }
buchen() {
  psql -h "$TMP" -p "$PORT" -U postgres -d ppc_sim -q -v ON_ERROR_STOP=1 -c \
    "SET ROLE ppc_core; SELECT * FROM journal.buchen(gen_random_uuid(), 'KUNDE_ANGELEGT', 1::smallint, current_date, 'sim-test', convert_to('{\"kunde\":\"K-$1\"}', 'UTF8'));" >/dev/null
}
erwarte_fehler() { if "$@" >"$TMP/aus" 2>&1; then echo "Fehler erwartet: $*" >&2; cat "$TMP/aus" >&2; exit 1; fi; }

"$BIN/ppc-core" migrieren >/dev/null
buchen 1; buchen 2
"$BIN/ppc-ledger" siegeln "$TMP/siegel"
"$BIN/ppc-ledger" zeitstempeln "$TMP/siegel"
"$BIN/ppc-ledger" worm-ablegen "$TMP/siegel"
"$BIN/ppc-ledger" worm-ablegen "$TMP/siegel"   # Wiederholung: nichts doppelt
"$BIN/ppc-core" journal-export > "$TMP/journal.jsonl"
"$BIN/ppc-verify" siegel "$TMP/siegel" "$TMP/journal.jsonl" "$TMP/journal-sim-1.oeffentlich.json"
ls "$TMP/siegel"/siegel-000001.tsr >/dev/null
q() { psql -h "$TMP" -p "$PORT" -U postgres -d ppc_sim -tA -c "$1"; }
[[ "$(q "SELECT count(*) FROM journal.zeitstempel")" == 1 ]]
[[ "$(q "SELECT count(*) FROM journal.export WHERE art = 'worm'")" == 1 ]] \
  || { q "SELECT art, ziel FROM journal.export"; echo "WORM-Ablage fehlt" >&2; exit 1; }

# Documents (BEL-02): Create invoice, PDF and e-invoices in the WORM memory, repeat does not double,
# seal covers the receipt hash.
"$BIN/examples/beispiele" "$TMP/belege" >/dev/null
"$BIN/ppc-core" beleg-erzeugen "$TMP/belege/RE-2027-000001.modell.json" "$TMP/re.pdf"
"$BIN/ppc-core" belege-archivieren
"$BIN/ppc-core" belege-archivieren | grep -q "^0 Belegdateien"
[[ "$(q "SELECT count(*) FROM beleg.archiv")" == 3 ]] \
  || { q "SELECT * FROM beleg.archiv"; echo "Belege nicht im WORM-Speicher" >&2; exit 1; }
[[ "$(q "SELECT encode(pdf_sha256, 'hex') FROM beleg.beleg")" == "$(sha256sum "$TMP/re.pdf" | cut -d' ' -f1)" ]]

# Error 1: Signing service returns false signature → Seal will not be saved.
buchen 3
steuer "http://127.0.0.1:$SIGN/steuer/stoerung" '{"art":"falsche_signatur","anzahl":1}'
erwarte_fehler "$BIN/ppc-ledger" siegeln "$TMP/siegel"
[[ "$(q "SELECT count(*) FROM journal.siegel")" == 1 ]]
"$BIN/ppc-ledger" siegeln "$TMP/siegel"
# Disorder 2: TSA signed with foreign key → no timestamp.
steuer "http://127.0.0.1:$TSA/steuer/stoerung" '{"art":"fremder_schluessel","anzahl":1}'
erwarte_fehler "$BIN/ppc-ledger" zeitstempeln "$TMP/siegel"
[[ "$(q "SELECT count(*) FROM journal.zeitstempel")" == 1 ]]
"$BIN/ppc-ledger" zeitstempeln "$TMP/siegel"
# Disorder 3: WORM does not set the lock → Tray does not apply.
steuer "http://127.0.0.1:$WORM/steuer/stoerung" '{"art":"sperre_vergessen","anzahl":2}'
erwarte_fehler "$BIN/ppc-ledger" worm-ablegen "$TMP/siegel"
[[ "$(q "SELECT count(*) FROM journal.export WHERE art = 'worm'")" == 1 ]]
# Check all seals together with the receipt hash of the invoice (Merkle tree) without a shop.
"$BIN/ppc-core" journal-export > "$TMP/journal.jsonl"
"$BIN/ppc-verify" siegel "$TMP/siegel" "$TMP/journal.jsonl" "$TMP/journal-sim-1.oeffentlich.json"
echo "Simulatortest Signierdienst/Zeitstempel/WORM/Belege: in Ordnung"
