#!/usr/bin/env bash
# Co-author: OpenAI Codex
# Basic check for each change: format, clippy, tests, test vectors. Independent of GitHub (ShopPlan
# ADR-26): runs on the PC, in the mirror and in every CI. The GitHub actions only call these
# scripts.
set -euo pipefail
cd "$(dirname "$0")/.."

schritt() { printf '\n== %s ==\n' "$*"; }

schritt "Format"
cargo fmt --all -- --check

schritt "Clippy (Warnungen sind Fehler)"
cargo clippy --locked --workspace --all-targets -- -D warnings

schritt "Tests"
cargo test --locked --workspace

schritt "Testvektoren mit ppc-verify (getrennter Code)"
cargo run --locked -q -p ppc-verify -- vektoren journal/vektoren-v1.json

schritt "Sprachen der Oberflächen und Meldungen"
node ci/sprachen.mjs

schritt "Geheimnissuche"
ci/geheimnisse.sh

echo
echo "pruefen.sh: alles in Ordnung"
