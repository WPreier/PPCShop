#!/usr/bin/env bash
# Grundprüfung bei jeder Änderung: Format, Clippy, Tests, Testvektoren.
# Unabhängig von GitHub (ShopPlan ADR-26): läuft gleich auf dem PC, im Spiegel
# und in jeder CI. Die GitHub-Actions rufen nur diese Skripte auf.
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

schritt "Geheimnissuche"
ci/geheimnisse.sh

echo
echo "pruefen.sh: alles in Ordnung"
