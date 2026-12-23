#!/usr/bin/env bash
# Co-author: OpenAI Codex
# Daily seal run (ShopPlan chap. 06 level 3, "Public seal"):
#   1. ppc-ledger siegelt den offenen Bereich des Journals (Signierdienst auf der Signier-VM),
#   1a. qualifizierter Zeitstempel je Siegel (RFC 3161, eIDAS), Datei siegel-NNNNNN.tsr,
#   1b. Siegel und Zeitstempel mit Compliance-Sperre in den WORM-Speicher,
#   2. the seal file comes as a commit to the public repository ppcshop seal,
#   3. erst wenn der Commit beim Server liegt, bucht ppc-ledger SIEGEL_VEROEFFENTLICHT
#      with the commit that added the file.
# Each step is repeatable: one canceled run is made up for the next, and nothing is booked twice
# (application UUID from seal, type and commit).
#
# Environment (via EnvironmentFile of the systemd unit):
#   PPC_SIEGEL_REPO      lokaler Klon von ppcshop-siegel (Remote "origin", Git-Identität gesetzt)
#   PPC_SIEGEL_ZWEIG     Zweig im Repository (Vorgabe main)
#   PPC_LEDGER           Programm ppc-ledger (Vorgabe aus PATH)
#   PPC_DATABASE_URL, PPC_DATABASE_CA, PPC_SIGNER_* , PPC_TSA_*, PPC_WORM_* wie ppc-ledger
#   (ohne PPC_TSA_URL bzw. PPC_WORM_ENDPUNKT wird der jeweilige Schritt übersprungen und gemeldet)
set -euo pipefail

REPO="${PPC_SIEGEL_REPO:?PPC_SIEGEL_REPO fehlt}"
ZWEIG="${PPC_SIEGEL_ZWEIG:-main}"
LEDGER="${PPC_LEDGER:-ppc-ledger}"
NACHHOLEN=7   # so viele jüngste Siegel werden auf fehlende Buchung geprüft

cd "$REPO"
git fetch -q origin "$ZWEIG"
git merge -q --ff-only "origin/$ZWEIG"

"$LEDGER" siegeln "$REPO/siegel"
if [[ -n "${PPC_TSA_URL:-}" ]]; then
  "$LEDGER" zeitstempeln "$REPO/siegel"
else
  echo "Hinweis: PPC_TSA_URL fehlt, kein Zeitstempel" >&2
fi
# Fehlt eine Datei (Abbruch nach dem Ablegen), schreibt siegel-export sie neu;
# existing files remain byte-equal.
"$LEDGER" siegel-export "$REPO/siegel" >/dev/null
# Public page /siegel/ (index.html and index.<language>.html next to the folder siegel/).
"$LEDGER" siegel-seite "$REPO/siegel" "$REPO/index.html" >/dev/null
if [[ -n "${PPC_WORM_ENDPUNKT:-}" ]]; then
  "$LEDGER" worm-ablegen "$REPO/siegel"
else
  echo "Hinweis: PPC_WORM_ENDPUNKT fehlt, keine WORM-Ablage" >&2
fi

if [[ -n "$(git status --porcelain -- siegel 'index*.html')" ]]; then
  git add -- siegel 'index*.html'
  git commit -q -m "Siegel $(date -u +%Y-%m-%d)"
fi
git push -q origin "HEAD:$ZWEIG"
git fetch -q origin "$ZWEIG"

# Only what has arrived in the public repository is booked.
mapfile -t DATEIEN < <(find siegel -maxdepth 1 -name 'siegel-*.json' | sort | tail -n "$NACHHOLEN")
for f in "${DATEIEN[@]}"; do
  c="$(git log -n 1 --diff-filter=A --format=%H "origin/$ZWEIG" -- "$f")"
  if [[ -z "$c" ]]; then
    echo "noch nicht veröffentlicht: $f" >&2
    continue
  fi
  "$LEDGER" veroeffentlicht "$f" siegel_repo "ppcshop-siegel@$c"
done
