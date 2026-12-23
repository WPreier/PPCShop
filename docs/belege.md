# Belege (ppc-docgen)

Modulwoche 3, Arbeitspaket AP-2 (ShopPlan Kap. 08, 12, 17, 40; Tests BEL-01, BEL-02, BEL-06, Vorstufe BEL-07/08). Umsetzung: `crates/ppc-docgen`, Vorlage `vorlagen/belege/beleg.typ`, Migration 0009, Prüfung `ci/belege-pruefen.sh`.

## Vorlage 2 · 0.8.18 · Co-author OpenAI Codex

Für PPCShop gelten ppcshop.at und rechnung@ppcshop.at. Testrechnungen und Gutschriften auf ShopLab verwenden die Sparkasse Baden mit der IBAN aus der privaten Datei ~/shoplab/secrets/sample-iban (0600). Bei fehlendem oder ungültigem Wert stoppt der Test. Die Datei gehört nicht ins Repository. Öffentliche Testdaten verwenden eine Muster-IBAN. Innerhalb Österreichs entfällt der BIC auch in den elektronischen Zahlungsdaten. Das Skontodatum muss zwischen Ausstellung und Fälligkeit einschließlich liegen. Auftragsbestätigungen zeigen die Auftragssumme ohne Zahlungsdaten, Zahlungsreferenz oder Bankverbindung. ShopLab-Muster enthalten keinen Zahlungs-QR-Code.

## Vorlage 3 · 0.8.29 · Englische Belege

Mit `"sprache": "en"` im Belegmodell erscheinen Titel, Beschriftungen, Zahlungstext, Steuerhinweise, Datum und Zahlen auf Englisch, auch in der E-Rechnung. Ohne Angabe bleibt der Beleg Deutsch und das gespeicherte Modell unverändert. Deutsche Belege sehen gleich aus wie mit Vorlage 2, nur die Kennung der Vorlage ist neu. Artikeltexte, Rabattgrund und Hinweise des Verkäufers kommen aus den Daten und werden nicht übersetzt. Welche Fassung bei einem englischen Beleg rechtlich gilt, ist noch mit der Steuerberatung zu klären.

## Ablauf

1. Der Shop baut aus Auftrag, Forderung oder Lieferung ein **Belegmodell** `beleg/1` (`ppc_docgen::modell::Beleg`, JSON). Beträge sind ganze Cent, Mengen Tausendstel, Steuersätze Hundertstel-Prozent. Gleitkommazahlen gibt es nicht.
2. `ablage::ablegen` prüft Rechnung und Pflichtangaben **vor** der Nummernvergabe. Ein fehlerhafter Beleg verbraucht keine Nummer.
3. Die Belegnummer kommt aus `beleg.naechste_nummer` (ppc-beleg, Migration 0004) in derselben Transaktion: lückenlos je Kreis und Jahr, z. B. `RE-2027-000001`.
4. `erzeugen` rechnet die Summen, schreibt die E-Rechnung (XML), setzt das PDF mit Typst und prüft, dass der sichtbare Text dieselben Werte zeigt wie das XML (Nummer, Zahlungsreferenz, Netto, Steuer, Brutto, Zahlbetrag, UID).
5. Modell, PDF und XML-Dateien werden in `beleg.beleg` und `beleg.datei` gespeichert und ein Ereignis ins Journal gebucht. Sein `doc_sha256` ist der SHA-256 des PDF, damit steht der Beleg im Merkle-Baum des nächsten Tagessiegels.
6. `ppc-core belege-archivieren` legt noch nicht archivierte Dateien im WORM-Speicher ab (S3 Object Lock, Sperre bis Ende des siebenten Folgejahres, SD-03) und vermerkt das in `beleg.archiv`.

Aus dem gespeicherten Modell entsteht jederzeit wieder **dasselbe PDF, Byte für Byte** (feste Schriften im Programm, feste Dokumentkennung aus der Nummer, Datum aus dem Belegdatum). `ablage::nachpruefen` vergleicht das mit Datenbank und Journal.

## Belegarten

| Kreis | Art | Titel im PDF | Journal | E-Rechnung eingebettet | Zahlungsaufforderung |
|---|---|---|---|---|---|
| RE | Rechnung | Rechnung | RECHNUNG_ERSTELLT | ebInterface 6.1 + Factur-X (CII EN 16931) | ja (EPC-QR) |
| GU | Gutschrift | Gutschrift | GUTSCHRIFT_ERSTELLT | ebInterface 6.1 + Factur-X | nein (Auszahlung durch PPC) |
| LS | Lieferschein | Lieferschein | LIEFERSCHEIN_ERSTELLT (neu) | – | nein, ohne Preise |
| AU | Auftragsbestätigung | Auftragsbestätigung | AUFTRAGSBESTAETIGUNG_ERSTELLT (neu) | – | nein |
| MA | Mahnung | Zahlungserinnerung (Stufe 1) bzw. Mahnung | MAHNUNG_ERSTELLT | – | ja |
| AN | Angebot | Angebot | ANGEBOT_ERSTELLT | – | nein |

Die [Zahlungsreferenz](zahlungsreferenz.md) entfällt auf der Auftragsbestätigung.

**Peppol (UBL 2.1, BIS Billing 3.0)** wird für Rechnung und Gutschrift getrennt erzeugt (`ubl::erzeugen`) und nicht eingebettet. Es geht später an den Zugangspunkt.

## Dateien im PDF

Das PDF ist **PDF/A-3b** und enthält als zugehörige Dateien (`AFRelationship /Alternative`, `text/xml`):

* `ebinterface.xml`: ebInterface 6.1 (Österreich, auch für den Bund über das USP)
* `factur-x.xml`: UN/CEFACT CII D16B, Profil EN 16931 (Factur-X/ZUGFeRD). Die XMP-Metadaten tragen die Factur-X-Angaben (`fx:DocumentType INVOICE`, `ConformanceLevel EN 16931`) als PDF/A-Erweiterungsschema.

## Rechnen

* Je Zeile Menge × Einzelpreis, kaufmännisch auf Cent gerundet (halbe Cent vom Nullpunkt weg).
* Steuer **je Kategorie und Satz** aus der Summe der Zeilen, einmal gerundet (EN 16931 BR-CO-17).
* Zahlbetrag = Brutto − schon bezahlt (Karte, PayPal, Vorauszahlung). Skonto wird als Hinweis mit Datum und Betrag gedruckt und im XML als Zahlungsbedingung angegeben.
* Steuerkategorien: S (Normal-/ermäßigter Satz), Z (0 %), AE (Reverse Charge), K (ig. Lieferung), G (Ausfuhr). E (steuerfrei) wird abgelehnt, bis das Modell einen Befreiungsgrund hat. Vermerke nach § 11 UStG und VATEX-Codes kommen aus der Kategorie.

## Pflichtangaben

`pflicht::pruefen` lehnt ab, wenn bei einer Rechnung oder Gutschrift etwas fehlt (§ 11 UStG): Name und Anschrift beider Seiten, UID des Verkäufers, fortlaufende Nummer, Datum, Leistungsdatum oder -zeitraum, Menge und Bezeichnung, Entgelt und Steuer je Satz, UID des Empfängers ab 10.000 € brutto sowie immer bei K und AE (dann EU-Land Pflicht), Bezug auf die Rechnung bei der Gutschrift, Mandat und Gläubiger-ID bei SEPA-Lastschrift.

## Datenbank (Migration 0009)

* `beleg.beleg`: Nummer, Art, Kreis, Jahr, Datum, Empfänger, Netto/Steuer/Brutto/Zahlbar, Zahlungsreferenz, Bezug, Modell (jsonb), Vorlage (`beleg-3@<hash>`), Journal-Ereignis. CHECKs: Kreis passt zur Art, Jahr zur Nummer, Brutto = Netto + Steuer, Gutschrift nur mit Bezug; Trigger prüft die Zahlungsreferenz gegen `beleg.zahlungsreferenz(nummer)`.
* `beleg.datei`: Inhalt (bytea) mit `CHECK (sha256 = sha256(inhalt))`, PDF beginnt mit `%PDF-`.
* `beleg.archiv`: WORM-Schlüssel, Version, Sperrfrist.
* Alle drei sind **unveränderlich** (kein UPDATE, DELETE, TRUNCATE, auch nicht für `postgres`). `ppc_core` darf SELECT und INSERT, `ppc_verify` nur SELECT.
* Neue Ereignistypen LIEFERSCHEIN_ERSTELLT, AUFTRAGSBESTAETIGUNG_ERSTELLT (`nur_information`). Rückbau nur, solange es keine Belege und keine solchen Ereignisse gibt.

## Kommandos

```sh
cargo run -p ppc-docgen --example beispiele -- ziel/belege          # 16 Beispielbelege (Deutsch und Englisch)
PPC_DATABASE_URL=… cargo run -p ppc-core -- beleg-erzeugen beleg.json [beleg.pdf]
PPC_DATABASE_URL=… PPC_WORM_ENDPUNKT=… PPC_WORM_BUCKET=… PPC_WORM_SCHLUESSEL_ID=… \
  PPC_WORM_GEHEIMNIS=datei cargo run -p ppc-core -- belege-archivieren
ci/belege-pruefen.sh                                                # veraPDF, XSD, Schematron
```

## Tests

| Szenario | Test |
|---|---|
| BEL-01 Rechnungsnummern lückenlos und eindeutig bei 50 parallelen Bestellungen | `belege_db::bel_01_parallele_rechnungen_lueckenlos_und_eindeutig` (50 Threads) |
| BEL-02 Rechnung: PDF/A gültig, Pflichtangaben § 11 UStG, im WORM-Archiv, Hash im Journal | `belege::bel_02_alle_belegarten_entstehen_als_pdf_a3`, `belege_db::bel_02_…`, `pflichtangaben_fehlen_kein_beleg`, `pflichtmangel_verbraucht_keine_nummer`, veraPDF in CI, WORM im Simulatortest |
| BEL-03 bis BEL-05 (Mails, Papierausnahme) | offen, kommen mit dem Mailversand (M-Con) |
| BEL-06 E-Rechnung an Firmenkunden: Factur-X und ebInterface eingebettet, Inhalt gleich dem sichtbaren PDF | `belege::bel_06_…`, XSD ebInterface 6.1 und CII, Schematron EN 16931 in CI |
| BEL-07, BEL-08 Peppol (Bund, ecosio) | Vorstufe: UBL wird erzeugt und gegen Schema, EN 16931 und Peppol BIS 3 geprüft (`belege::bel_07_…`, CI); Übermittlung über ecosio offen |

Zusätzlich ohne eigene Szenarionummer: Steuer und Rundung (`steuer_je_satz_und_rundung`, `skonto_und_vorauszahlung`, Einheitentests in `rechnen`), Unveränderlichkeit und Nachprüfung (`belege_sind_unveraenderlich`, `gleiche_daten_gleiche_bytes`), Mahnstufen, ig. Lieferung.

Die CI (Job `belege`) holt veraPDF 1.28, Saxon-HE 12, die Schemas und die Regeln (EN 16931 1.3.17, OpenPeppol 2026.11) in festen Fassungen aus Maven Central (`ci/belege/pom.xml`). Ein Gegentest (falscher Zahlbetrag) muss von BR-CO-16 erkannt werden. Die Beispielbelege liegen danach als CI-Artefakt `belege` bereit.

## Auslegungen (bestätigt)

Alle zehn Auslegungen hat Wolfgang Preier am 16.12.2026 um 00:52 bestätigt.

1. **Gestaltung:** Statt eines Logos steht oben rechts die Wortmarke „PPC“ mit „Penguin Power Communication“. Eine Logo-Datei liegt nicht im Repository und kann später ersetzt werden. Akzentfarbe Dunkelblau `#1f4e79`, Schrift Source Sans 3 (OFL 1.1, im Programm eingebettet), Anschriftfeld nach DIN 5008 (Fensterkuvert), Fußzeile mit Firmenangaben, Bank und UID in drei Spalten.
2. **Ereignistypen:** Statt eines gemeinsamen BELEG_ERSTELLT hat jede Belegart ihr eigenes Ereignis (die vier aus Migration 0001 plus zwei neue). So bleibt der Typenkatalog eindeutig für die Prüfung.
3. Zahlungs-QR-Codes sind außerhalb des Mustermodus auf offene Rechnungen und Mahnungen mit Überweisung beschränkt.
4. **UID des Empfängers** ab 10.000 € brutto Pflicht (§ 11 Abs. 1 Z 2 UStG) und immer bei ig. Lieferung und Reverse Charge. Steuerfreie Umsätze (Kategorie E) erst mit Befreiungsgrund im Modell.
5. **Mahnung:** Mahnspesen und Zinsen ohne Umsatzsteuer (Schadenersatz). Stufe 1 heißt „Zahlungserinnerung“, ab Stufe 2 „Mahnung“.
6. **Peppol:** UBL nur, wenn ein Bestellzeichen des Kunden (BuyerReference) und ein Peppol- oder E-Mail-Endpunkt bekannt sind; UBL wird nicht eingebettet, nur CII und ebInterface.
7. **Szenarien BEL-03 bis BEL-05:** Die ursprüngliche Zuordnung war falsch begründet: ShopPlan `tests/szenarien.md` legt BEL-03 bis BEL-05 schon fest (Mails, Papierausnahme). Berichtigt am 16.12.2026: Die Szenarionummern bleiben wie im Plan, die Prüfungen von Pflichtangaben, Steuer und Unveränderlichkeit stehen ohne eigene Nummer bei BEL-02 bzw. als Zusatz (Tabelle „Tests“).
8. **Rust 1.92** für `ppc-docgen` und damit für `ppc-core` (Typst 0.15 braucht das); die anderen Crates bleiben bei 1.88. Die CI baut ohnehin mit der aktuellen stabilen Fassung.
9. **Beispieldaten:** echte Firmenangaben von PPC, aber eine Beispiel-IBAN (AT61 1904 3002 3457 3201) und erfundene Kunden. Die echte Bankverbindung kommt aus der Konfiguration.
10. **Sicherheitsmeldungen:** Zwei Meldungen zu `quick-xml` (RUSTSEC-2026-0194/0195) kommen über Typst → hayagriva → citationberg. Literaturverzeichnisse und CSL-Dateien nutzt die Vorlage nicht und es kommen keine fremden XML-Dateien in Typst, deshalb „nicht betroffen“, Nachprüfung bis 31.3.2027 (`sicherheit/bewertungen.toml`).

## Noch offen

* Versand per Mail (M-Con) und Peppol-Zugangspunkt.
* Belegnummernformat mit der Steuerberatung abstimmen.
* Übergabe an die Buchhaltung (Kap. 12, wartet O-01).
* Belege in weiteren Sprachen (derzeit Deutsch und Englisch, [Sprachen](sprachen.md)).
