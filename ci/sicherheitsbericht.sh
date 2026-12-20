#!/usr/bin/env bash
# Co-author: OpenAI Codex
# Cyber Resilience Act (Regulation (EU) 2024/2847, Part II of Annex I): Identify, evaluate and
# document vulnerabilities in the components.
#
# Erzeugt ziel/sicherheitsbericht/bericht.md und bericht.json aus:
#   * cargo deny (weak spots, unmaintained and withdrawn packages, licenses)
#   * cargo metadata (number of components = scope of SBOM)
#   * Geheimnissuche (ci/geheimnisse.sh)
#   * eigene Bewertungen je Meldung in sicherheit/bewertungen.toml (wie VEX:
#     affected / not affected / fixed, with justification)
# The report always comes up; the traffic light in it says whether something is to be done. In the
# CI, the "Safety Report" workflow places it weekly and at each merge on the branch
# `sicherheitsberichte` from (online, with history).
set -uo pipefail
cd "$(dirname "$0")/.."
AUS=ziel/sicherheitsbericht
mkdir -p "$AUS"

cargo deny --version >/dev/null 2>&1 || { echo "FEHLER: cargo-deny fehlt (cargo install --locked cargo-deny)" >&2; exit 2; }

cargo deny --format json check advisories 2> "$AUS/advisories.jsonl" >/dev/null; echo $? > "$AUS/advisories.rc"
cargo deny --format json check licenses bans sources 2> "$AUS/lizenzen.jsonl" >/dev/null; echo $? > "$AUS/lizenzen.rc"
cargo metadata --locked --format-version 1 > "$AUS/metadata.json" 2>/dev/null
if ci/geheimnisse.sh > "$AUS/geheimnisse.txt" 2>&1; then echo 0 > "$AUS/geheimnisse.rc"; else echo 1 > "$AUS/geheimnisse.rc"; fi
rustc --version > "$AUS/rustc.txt"
cargo deny --version > "$AUS/deny.txt"

python3 -I ci/sicherheitsbericht.py "$AUS" "$PWD"
