#!/usr/bin/env bash
# Co-author: OpenAI Codex
# Reproducible Build (ShopPlan, chap. 46): builds twice in two separate directories and compares the
# checksum of the programs.
#
# Level 0 checks "same tool chain, other path, other time". The comparison of two building
# environments (e.g. B. CI and PC in the mirror) uses the same script and compares the SHA256SUMS
# output.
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
