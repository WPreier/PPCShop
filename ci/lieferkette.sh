#!/usr/bin/env bash
# Co-author: OpenAI Codex
# Supply chain (ShopPlan, chap. 46): Licenses and vulnerabilities of dependencies, embedded SBOM
# (cargo auditory), CycloneDX-SBOM.
#
# Needs cargo-deny, cargo-auditable and cargo-cyclonedx:
#   cargo install --locked cargo-deny cargo-auditable cargo-cyclonedx
# Ergebnisse unter ziel/lieferkette/.
set -euo pipefail
cd "$(dirname "$0")/.."
AUS=ziel/lieferkette
mkdir -p "$AUS"

fehlt=()
for p in deny auditable cyclonedx; do
  cargo "$p" --version >/dev/null 2>&1 || fehlt+=("cargo-$p")
done
if ((${#fehlt[@]})); then
  echo "FEHLER: nicht installiert: ${fehlt[*]}" >&2
  echo "  cargo install --locked ${fehlt[*]}" >&2
  exit 2
fi

echo "== cargo deny (Lizenzen, Advisories, Quellen, Doppelte) =="
cargo deny --locked check

echo "== Release-Build mit eingebetteter SBOM (cargo auditable) =="
cargo auditable build --locked --release --workspace --bins

echo "== CycloneDX-SBOM je Crate =="
cargo cyclonedx --format json --spec-version 1.5 --all --override-filename sbom
find crates -name 'sbom.json' -exec sh -c 'cp "$1" "'"$AUS"'/$(basename "$(dirname "$1")").cdx.json"' _ {} \;
find crates -name 'sbom.json' -delete

echo "== Prüfsummen der Programme =="
( cd target/release && sha256sum ppc-core ppc-ledger ppc-signer ppc-verify ppc-admin ) | tee "$AUS/SHA256SUMS"
echo "SBOMs und Prüfsummen in $AUS"
