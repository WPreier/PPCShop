#!/usr/bin/env bash
# Co-author: OpenAI Codex
# Vertragstest SD-04 bis SD-07 gegen das echte CRADiPa (ShopPlan Kap. 50 §4):
# baut cradipa-edge aus einem Klon von WPreier/CRADiPa auf dem festen Commit
# CRADIPA_COMMIT, startet ihn nur auf 127.0.0.1 und spielt den Test
# crates/ppc-cradipa/tests/echtes_cradipa.rs durch.
#
# CRADIPA points to the clone (default: ../cradipa). A new commit of CRADiPa is entered here only
# after green run.
set -euo pipefail
cd "$(dirname "$0")/.."
CRADIPA_COMMIT="${CRADIPA_COMMIT:-245668cf11170b3d0ff27ab12b519f301eb20428}"
CRADIPA="${CRADIPA:-$PWD/../cradipa}"
[[ -f "$CRADIPA/crates/cradipa-edge/Cargo.toml" ]] || { echo "CRADiPa fehlt: CRADIPA=$CRADIPA" >&2; exit 2; }

ist="$(git -C "$CRADIPA" rev-parse HEAD)"
if [[ "$ist" != "$CRADIPA_COMMIT" ]]; then
  echo "CRADiPa steht auf $ist, erwartet $CRADIPA_COMMIT" >&2
  exit 2
fi

cargo build --locked -q --release --manifest-path "$CRADIPA/Cargo.toml" -p cradipa-edge
PORT=$((20000 + RANDOM % 20000))
LOG="$(mktemp)"
CRADIPA_BIND="127.0.0.1:$PORT" "$CRADIPA/target/release/cradipa-edge" >"$LOG" 2>&1 &
PID=$!
trap 'kill $PID 2>/dev/null || true; rm -f "$LOG"' EXIT
for _ in $(seq 1 50); do
  curl -fsS "http://127.0.0.1:$PORT/health" >/dev/null 2>&1 && break
  sleep 0.2
done

CRADIPA_URL="http://127.0.0.1:$PORT" \
  cargo test --locked -p ppc-cradipa --test echtes_cradipa -- --nocapture
echo "cradipa-test.sh: Vertrag SD-04 bis SD-07 gegen CRADiPa $CRADIPA_COMMIT grün"
