# Sprachen

Stand 0.8.31 · 23.12.2026 · umgesetzt von Claude im Auftrag von Wolfgang Preier

## Welche Sprachen

Vorgabe: Alle lebenden europäischen Sprachen ohne Bulgarisch und Griechisch (wegen der Schriftzeichen) und ohne Esperanto und Latein. Umgesetzt sind 31 Sprachen. Jede ist im Shop, auf der Siegel-Seite und in der Administration vollständig:

* **Amtssprachen der EU in lateinischer Schrift (22):** Deutsch, Englisch, Französisch, Italienisch, Spanisch, Portugiesisch, Niederländisch, Polnisch, Tschechisch, Slowakisch, Slowenisch, Kroatisch, Ungarisch, Rumänisch, Schwedisch, Dänisch, Finnisch, Estnisch, Lettisch, Litauisch, Irisch und Maltesisch.
* **Staatssprachen weiterer europäischer Länder und Luxemburgs (7):** Norwegisch (Bokmål), Isländisch, Luxemburgisch, Albanisch, Bosnisch, Serbisch in lateinischer Schrift und Türkisch. Serbisch gilt auch für Browser mit Montenegrinisch.
* **Große Regionalsprachen (2):** Katalanisch und Galicisch.

Nicht enthalten:

* **Andere Schrift:** Bulgarisch, Griechisch, Ukrainisch, Belarussisch, Russisch, Mazedonisch, Armenisch und Georgisch, nach demselben Grund wie Bulgarisch und Griechisch.
* **Kleinere Regional- und Minderheitensprachen:** zum Beispiel Baskisch, Walisisch, Bretonisch, Färöisch, Friesisch, Sorbisch, Rätoromanisch, Samisch, Sardisch und Korsisch sowie Dialekte. Das ist eine Annahme und lässt sich ändern. Der Aufwand je Sprache steht unter „Eine Sprache ergänzen“.

Quellen: [Sprachen in Europa nach Sprecherzahl](https://en.wikipedia.org/wiki/List_of_languages_by_number_of_speakers_in_Europe), [Statistik Estland](https://stat.ee/en/news/243-mother-tongues-spoken-estonia). Die Zahlen in `sprachen/register.json` sind gerundete Werte für Europa, bei Estnisch weltweit. `null` heißt: nicht erhoben.

## Was übersetzt ist

| Bereich | Deutsch, Englisch | weitere Sprachen |
|---|---|---|
| Testshop mit Kundenkonto und Rechnungstest | fertig | fertig, 29 weitere Sprachen |
| Öffentliche Seite `/seal/` | fertig | fertig, 29 weitere Sprachen |
| Interne Administration | fertig | fertig, 29 weitere Sprachen, je 345 Texte. Fehlermeldungen des Servers bleiben Deutsch und Englisch. |
| Meldungen der Programme und der Admin-API | fertig | nicht vorgesehen |
| Belege (PDF, ebInterface, Factur-X, Peppol) | fertig | nicht vorgesehen, Rechtstexte zuerst klären |

Die Übersetzungen stammen von einer KI und wurden **nicht von Muttersprachlern geprüft**. Am unsichersten sind Maltesisch, Irisch, Luxemburgisch, Isländisch und Albanisch. Vor dem echten Verkauf in einer Sprache müssen die Texte geprüft werden. Artikeldaten, Namen und frei eingegebene Texte bleiben in der Sprache, in der sie erfasst wurden. AGB und Datenschutztexte gibt es in diesem Repository noch in keiner Sprache.

## Wo die Texte liegen

| Datei | Inhalt |
|---|---|
| `sprachen/register.json` | alle Sprachen mit Code, Eigenname und Sprecherzahl. `required` heißt: die Sprache muss in Shop und Siegel-Seite vollständig sein. |
| `sprachen/shop/<code>.json` | Texte des Testshops |
| `sprachen/siegel/<code>.json` | Texte der Siegel-Seite |
| `sprachen/admin/<code>.json` | Übersetzungen der Administration |
| `sprachen/admin/vorlage.json` | alle Texte der Administration, Englisch als Schlüssel und Deutsch als Wert |
| `sprachen/meldungen/en.tsv` | Meldungen der Programme, Deutsch und Englisch |
| `sprachen/meldungen/ausnahmen.json` | deutsche Wörter im Code, die keine Meldung sind |

`node ci/sprachen.mjs --write` erzeugt daraus `betrieb/shoplab/sprachen.js`, `betrieb/admin/sprachen.js`, `crates/ppc-ledger/src/sprachen.json` und die Vorlage der Administration. Diese Dateien nicht von Hand ändern.

`node ci/sprachen.mjs` prüft ohne zu schreiben und läuft in `ci/pruefen.sh`. Es meldet fehlende Texte, abweichende Platzhalter, HTML in Übersetzungen, veraltete erzeugte Dateien und deutsche Meldungen im Rust-Code ohne englischen Eintrag.

## Eine Sprache ergänzen

1. Code, Eigenname und Sprecherzahl in `sprachen/register.json` eintragen.
2. `sprachen/shop/<code>.json` und `sprachen/siegel/<code>.json` nach der deutschen Datei anlegen.
3. `node ci/sprachen.mjs --write` ausführen. Shop und Siegel-Seite bieten die Sprache danach an.

Für die Administration `sprachen/admin/vorlage.json` als `sprachen/admin/<code>.json` kopieren und die Werte übersetzen. Die Schlüssel bleiben englisch. Sobald die Datei vollständig ist, erscheint die Sprache nach `--write` in der Auswahl.

## Wie die Sprache gewählt wird

* **Shop:** `?lang=<code>` in der Adresse, sonst die Sprachen des Browsers, sonst Deutsch. `no` und `nn` ergeben Norwegisch (Bokmål), `cnr` und `sh` ergeben Serbisch. Die Auswahl steht nur in der Adresse. Es gibt kein Cookie und keine Speicherung im Browser.
* **Siegel-Seite:** eine Datei je Sprache, `index.html` ist Deutsch, daneben `index.en.html` und so weiter.
* **Administration:** Auswahlliste oben auf der Seite oder `?lang=<code>`, ohne Angabe Deutsch. Die geöffnete Ansicht bleibt beim Wechsel erhalten.
* **Programme:** `PPC_LANG=en` schaltet die Ausgabe auf Englisch. Deutsch bleibt Vorgabe, weil bestehende Abläufe die deutschen Meldungen lesen.
* **Admin-API:** Antworten enthalten neben `fehler` und `hinweis` auch `error` und `hint` auf Englisch.
* **Belege:** Feld `"sprache": "en"` im Belegmodell. Ohne Angabe Deutsch, das gespeicherte Modell bleibt dann wie bisher.

## Journal und Siegel

Übersetzt wird erst bei der Ausgabe. Journal, Datenbank, Hash-Vertrag und signierte Siegel enthalten immer die ursprünglichen Texte und Kennungen. Ereignistypen, API-Pfade und JSON-Felder werden nicht übersetzt. `ci/db-test.sh` prüft, dass der Journal-Export mit `PPC_LANG=en` Byte für Byte gleich bleibt.

## Übernahme auf den Server

Neu sind `sprachen.js` im Webroot des Shops (neben `index.html`, `lab.js`, `portal.js`) und `sprachen.js` im Webroot der Administration (neben `index.html`, `admin.js`). Fehlt die Datei, funktionieren die Seiten nicht. Die Programme heißen `core-0829` und `admin-0829`. Für 0.8.31 genügt es, in beiden Webroots die Dateien `index.html`, `sprachen.js`, `lab.js` und `admin.js` zu ersetzen. Die Programme und die Datenbank bleiben gleich.
