#!/usr/bin/env bash
# Co-author: OpenAI Codex
# Mystery search for all files in the repository (ShopPlan, chap. 17, week 1).
#
# Take gitleaks when it is installed (in the CI always). Otherwise a simple built-in search for
# typical keys, so that the test never completely fails without an additional program.
set -euo pipefail
cd "$(dirname "$0")/.."

if command -v gitleaks >/dev/null 2>&1; then
  exec gitleaks detect --source . --redact --no-banner --exit-code 1
fi

echo "gitleaks nicht installiert: eingebaute Suche"
MUSTER='-----BEGIN ([A-Z ]+ )?PRIVATE KEY-----|AKIA[0-9A-Z]{16}|sk_(live|test)_[0-9A-Za-z]{16,}|rk_live_[0-9A-Za-z]{16,}|whsec_[0-9A-Za-z]{16,}|gh[pousr]_[0-9A-Za-z]{30,}|xox[baprs]-[0-9A-Za-z-]{10,}|postgres(ql)?://[^:/ ]+:[^@/ ]{6,}@'
if git ls-files -z | xargs -0 grep -I -n -E "$MUSTER" -- 2>/dev/null | grep -v -E '^ci/geheimnisse\.sh:'; then
  echo "FEHLER: mögliches Geheimnis gefunden (siehe oben)" >&2
  exit 1
fi
echo "keine Geheimnisse gefunden"
