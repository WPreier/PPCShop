#!/usr/bin/env bash
# Reproduzierbarer Build (ShopPlan Kap. 46): baut zweimal in zwei getrennten
# Verzeichnissen und vergleicht die Prüfsummen der Programme.
#
# Stufe 0 prüft "gleiche Werkzeugkette, anderer Pfad, andere Zeit". Der
# Vergleich zweier Bauumgebungen (z. B. CI und PC im Spiegel) nutzt dasselbe
# Skript und vergleicht die ausgegebenen SHA256SUMS.
set -euo pipefail
cd "$(dirname "$0")/.."
QUELLE="$(pwd)"
TMP="$(mktemp -d)"
trap 'rm -rf "$TMP"' EXIT

export SOURCE_DATE_EPOCH="$(git log -1 --format=%ct)"
export CARGO_INCREMENTAL=0

bauen() {
  local ziel="$1"
  git -C "$QUELLE" worktree add --detach "$ziel" HEAD >/dev/null
  (
    cd "$ziel"
    RUSTFLAGS="--remap-path-prefix=$ziel=/ppcshop --remap-path-prefix=$HOME/.cargo=/cargo" \
      cargo build --locked --release --workspace --bins -q
    cd target/release && sha256sum ppc-core ppc-ledger ppc-signer ppc-verify ppc-admin
  ) > "$ziel.sums"
  git -C "$QUELLE" worktree remove --force "$ziel"
}

bauen "$TMP/a"
sleep 2
bauen "$TMP/b"

cat "$TMP/a.sums"
if diff -u "$TMP/a.sums" "$TMP/b.sums"; then
  echo "reproduzierbar: beide Builds gleich"
else
  echo "FEHLER: Builds unterscheiden sich" >&2
  exit 1
fi
