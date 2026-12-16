#!/usr/bin/env bash
# Prüfung der Belege (BEL-02, BEL-06, BEL-07, ShopPlan Kap. 12 und 40):
#
#   1. Alle Beispielbelege erzeugen (crates/ppc-docgen/examples/beispiele.rs).
#   2. veraPDF: jedes PDF ist PDF/A-3b.
#   3. XML-Schema: ebinterface.xml (ebInterface 6.1), factur-x.xml (CII D16B),
#      Peppol-Datei (UBL 2.1 Invoice bzw. CreditNote).
#   4. Schematron: EN 16931 für CII und UBL, Peppol BIS Billing 3.0 für UBL.
#
# Werkzeuge und Regeln kommen in festen Fassungen aus Maven Central
# (ci/belege/pom.xml) und werden zwischengespeichert. Braucht Java ≥ 17 und
# Maven. Unabhängig von GitHub (ShopPlan ADR-26).
set -euo pipefail
cd "$(dirname "$0")/.."

ZWISCHEN="${PPC_BELEGPRUEFUNG:-${XDG_CACHE_HOME:-$HOME/.cache}/ppc-belegpruefung}"
LIB="$ZWISCHEN/lib"
X="$ZWISCHEN/x"
# Zwischenspeicher gilt, solange pom.xml gleich ist (Prüfsumme, nicht Dateizeit:
# nach einem frischen Checkout ist die pom.xml immer neuer als der Cache).
POM_SUMME="$(sha256sum ci/belege/pom.xml | cut -d' ' -f1)"
if [[ "$(cat "$ZWISCHEN/fertig" 2>/dev/null)" != "$POM_SUMME" ]]; then
  rm -rf "$ZWISCHEN" && mkdir -p "$LIB" "$X"
  # Plugin voll angegeben und in bewährter Fassung: Das Kürzel „dependency:“
  # löst Maven zur neuesten Fassung auf (3.11.0); deren JAR lieferte
  # repo.maven.apache.org den GitHub-Läufern im Dezember 2026 nicht aus (404),
  # obwohl die Metadaten sie schon nennen. Bis zu drei Versuche, ab dem zweiten
  # mit -U, damit Maven einen zwischengespeicherten Fehlschlag neu prüft.
  # Geladen wird über den Google-Spiegel (ci/belege/settings.xml), weil
  # repo.maven.apache.org die GitHub-Läufer drosselt (HTTP 429).
  # Strenge Prüfsummen: -C bricht bei falscher SHA-1 ab.
  NEU=()
  for versuch in 1 2 3; do
    mvn -q -B -C "${NEU[@]}" -s ci/belege/settings.xml -f ci/belege/pom.xml \
      -Dmaven.wagon.http.retryHandler.count=3 -Dmaven.wagon.httpconnectionManager.ttlSeconds=25 \
      org.apache.maven.plugins:maven-dependency-plugin:3.8.1:copy-dependencies \
      -DoutputDirectory="$LIB" && break
    [[ "$versuch" == 3 ]] && { echo "Maven: Abhängigkeiten nicht ladbar" >&2; exit 1; }
    echo "Maven: Versuch $versuch gescheitert, neuer Versuch in 20 s" >&2
    sleep 20
    NEU=(-U)
  done
  for j in "$LIB"/ph-*.jar "$LIB"/phive-*.jar; do
    unzip -q -o "$j" 'external/*' 'schemas/*' -d "$X" 2>/dev/null || true
  done
  echo "$POM_SUMME" > "$ZWISCHEN/fertig"
fi

AUS="$(mktemp -d)"
trap 'rm -rf "$AUS"' EXIT
cargo run --locked -q -p ppc-docgen --example beispiele -- "$AUS/belege"

java_() { java -cp "$LIB/*" "$@" 2> >(grep -v '^Picked up' >&2); }
FEHLER=0

echo "== veraPDF (PDF/A-3b) =="
ERG="$(java_ org.verapdf.apps.GreenfieldCliWrapper --flavour 3b --format text "$AUS"/belege/*.pdf)"
echo "$ERG"
ANZAHL="$(ls "$AUS"/belege/*.pdf | wc -l)"
[[ "$(grep -c '^PASS ' <<<"$ERG")" == "$ANZAHL" ]] || FEHLER=1

P=ci/belege/Pruefen.java
U="$X/external/schemas/ubl21"
UBL_BASIS=("$X/schemas/CCTS_CCT_SchemaModule.xsd" "$X/schemas/xmldsig-core-schema.xsd"
  "$X/schemas/XAdES01903v132-201601.xsd" "$X/schemas/XAdES01903v141-201601.xsd")
EN="$X/external/schematron/1.3.17"
PEPPOL="$X/external/schematron/openpeppol/2026.11/xslt"

echo "== XML-Schema und Schematron =="
for f in "$AUS"/belege/*.ebinterface.xml; do
  java_ "$P" xsd "$f" "$X/external/schemas/ebinterface/ebinterface-6.1.xsd" || FEHLER=1
done
for f in "$AUS"/belege/*.factur-x.xml; do
  java_ "$P" xsd "$f" "$X/external/schemas/d16b/data/standard/CrossIndustryInvoice_100pD16B.xsd" || FEHLER=1
  java_ "$P" sch "$f" "$EN/cii/EN16931-CII-validation.xslt" || FEHLER=1
done
for f in "$AUS"/belege/*.peppol-ubl.xml; do
  if grep -q '<CreditNote' "$f"; then haupt="$U/maindoc/UBL-CreditNote-2.1.xsd"; else haupt="$U/maindoc/UBL-Invoice-2.1.xsd"; fi
  java_ "$P" xsd "$f" "${UBL_BASIS[@]}" "$haupt" || FEHLER=1
  java_ "$P" sch "$f" "$PEPPOL/CEN-EN16931-UBL.xslt" || FEHLER=1
  java_ "$P" sch "$f" "$PEPPOL/PEPPOL-EN16931-UBL.xslt" || FEHLER=1
done

# Gegenprobe: eine kaputte Datei muss durchfallen, sonst prüft die Prüfung nichts.
sed 's#<ram:DuePayableAmount>[^<]*#<ram:DuePayableAmount>1.00#' "$AUS"/belege/RE-2027-000001.factur-x.xml > "$AUS/kaputt.xml"
if java_ "$P" sch "$AUS/kaputt.xml" "$EN/cii/EN16931-CII-validation.xslt" >/dev/null; then
  echo "Gegenprobe: falscher Zahlbetrag wurde NICHT erkannt"; FEHLER=1
else
  echo "Gegenprobe: falscher Zahlbetrag erkannt (BR-CO-16)"
fi

if [[ -n "${PPC_BELEGE_AUSGABE:-}" ]]; then
  mkdir -p "$PPC_BELEGE_AUSGABE" && cp "$AUS"/belege/* "$PPC_BELEGE_AUSGABE"/
fi
[[ "$FEHLER" == 0 ]] && echo "belege-pruefen.sh: alles in Ordnung" || { echo "belege-pruefen.sh: FEHLER"; exit 1; }
