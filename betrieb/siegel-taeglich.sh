#!/usr/bin/env bash
# Täglicher Siegellauf (ShopPlan Kap. 06 Ebene 3, "Öffentliche Siegel"):
#   1. ppc-ledger siegelt den offenen Bereich des Journals,
#   2. die Siegeldatei kommt als Commit in das öffentliche Repository ppcshop-siegel,
#   3. erst wenn der Commit beim Server liegt, bucht ppc-ledger SIEGEL_VEROEFFENTLICHT
#      mit dem Commit, der die Datei hinzugefügt hat.
# Jeder Schritt ist wiederholbar: ein abgebrochener Lauf wird beim nächsten nachgeholt,
# doppelt gebucht wird nichts (Antrags-UUID aus Siegel, Art und Commit).
#
# Umgebung (über EnvironmentFile der systemd-Einheit):
#   PPC_SIEGEL_REPO      lokaler Klon von ppcshop-siegel (Remote "origin", Git-Identität gesetzt)
#   PPC_SIEGEL_ZWEIG     Zweig im Repository (Vorgabe main)
#   PPC_LEDGER           Programm ppc-ledger (Vorgabe aus PATH)
#   PPC_DATABASE_URL, PPC_DATABASE_CA, PPC_SIGNER_SCHLUESSEL, PPC_SIGNER_ZUSTAND wie ppc-ledger
set -euo pipefail

REPO="${PPC_SIEGEL_REPO:?PPC_SIEGEL_REPO fehlt}"
ZWEIG="${PPC_SIEGEL_ZWEIG:-main}"
LEDGER="${PPC_LEDGER:-ppc-ledger}"
NACHHOLEN=7   # so viele jüngste Siegel werden auf fehlende Buchung geprüft

cd "$REPO"
git fetch -q origin "$ZWEIG"
git merge -q --ff-only "origin/$ZWEIG"

"$LEDGER" siegeln "$REPO/siegel"
# Fehlt eine Datei (Abbruch nach dem Ablegen), schreibt siegel-export sie neu;
# vorhandene Dateien bleiben byte-gleich.
"$LEDGER" siegel-export "$REPO/siegel" >/dev/null
# Öffentliche Seite /siegel/ (index.html neben dem Ordner siegel/).
"$LEDGER" siegel-seite "$REPO/siegel" "$REPO/index.html" >/dev/null

if [[ -n "$(git status --porcelain -- siegel index.html)" ]]; then
  git add -- siegel index.html
  git commit -q -m "Siegel $(date -u +%Y-%m-%d)"
fi
git push -q origin "HEAD:$ZWEIG"
git fetch -q origin "$ZWEIG"

# Gebucht wird nur, was im öffentlichen Repository angekommen ist.
mapfile -t DATEIEN < <(find siegel -maxdepth 1 -name 'siegel-*.json' | sort | tail -n "$NACHHOLEN")
for f in "${DATEIEN[@]}"; do
  c="$(git log -n 1 --diff-filter=A --format=%H "origin/$ZWEIG" -- "$f")"
  if [[ -z "$c" ]]; then
    echo "noch nicht veröffentlicht: $f" >&2
    continue
  fi
  "$LEDGER" veroeffentlicht "$f" siegel_repo "ppcshop-siegel@$c"
done
