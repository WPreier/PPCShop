> [German source](../../docs/sprachen.md)

# Languages

As of 0.8.31 · 23 December 2026 · implemented by Claude on behalf of Wolfgang Preier

## Which languages

Requirement: all living European languages except Bulgarian and Greek (because of the script) and except Esperanto and Latin. 31 languages are in place. Each is complete in the shop, on the seal page and in the administration:

* **Official languages of the EU in Latin script (22):** German, English, French, Italian, Spanish, Portuguese, Dutch, Polish, Czech, Slovak, Slovene, Croatian, Hungarian, Romanian, Swedish, Danish, Finnish, Estonian, Latvian, Lithuanian, Irish and Maltese.
* **State languages of further European countries and of Luxembourg (7):** Norwegian (Bokmål), Icelandic, Luxembourgish, Albanian, Bosnian, Serbian in Latin script and Turkish. Serbian is also used for browsers set to Montenegrin.
* **Large regional languages (2):** Catalan and Galician.

Not included:

* **Other scripts:** Bulgarian, Greek, Ukrainian, Belarusian, Russian, Macedonian, Armenian and Georgian, for the same reason as Bulgarian and Greek.
* **Smaller regional and minority languages:** for example Basque, Welsh, Breton, Faroese, Frisian, Sorbian, Romansh, Sami, Sardinian and Corsican, and dialects. This is an assumption and can be changed. The work per language is described under "Adding a language".

Sources: [Languages of Europe by number of speakers](https://en.wikipedia.org/wiki/List_of_languages_by_number_of_speakers_in_Europe), [Statistics Estonia](https://stat.ee/en/news/243-mother-tongues-spoken-estonia). The figures in `sprachen/register.json` are rounded values for Europe, worldwide for Estonian. `null` means: not collected.

## What is translated

| Area | German, English | other languages |
|---|---|---|
| Test shop with customer account and invoice test | done | done, 29 more languages |
| Public page `/seal/` | done | done, 29 more languages |
| Internal administration | done | done, 29 more languages, 345 texts each. Error messages from the server stay German and English. |
| Messages of the programs and the admin API | done | not planned |
| Documents (PDF, ebInterface, Factur-X, Peppol) | done | not planned, legal texts must be settled first |

The translations were made by an AI and have **not been reviewed by native speakers**. The least certain are Maltese, Irish, Luxembourgish, Icelandic and Albanian. The texts must be reviewed before real sales start in a language. Product data, names and free text stay in the language in which they were entered. This repository does not yet contain terms and conditions or privacy texts in any language.

## Where the texts are

| File | Contents |
|---|---|
| `sprachen/register.json` | all languages with code, own name and number of speakers. `required` means: the language must be complete in the shop and on the seal page. |
| `sprachen/shop/<code>.json` | texts of the test shop |
| `sprachen/siegel/<code>.json` | texts of the seal page |
| `sprachen/admin/<code>.json` | translations of the administration |
| `sprachen/admin/vorlage.json` | all texts of the administration, English as key and German as value |
| `sprachen/meldungen/en.tsv` | messages of the programs, German and English |
| `sprachen/meldungen/ausnahmen.json` | German words in the code that are not messages |

`node ci/sprachen.mjs --write` generates `betrieb/shoplab/sprachen.js`, `betrieb/admin/sprachen.js`, `crates/ppc-ledger/src/sprachen.json` and the administration template from them. Do not edit these files by hand.

`node ci/sprachen.mjs` checks without writing and runs in `ci/pruefen.sh`. It reports missing texts, differing placeholders, HTML in translations, outdated generated files and German messages in the Rust code without an English entry.

## Adding a language

1. Enter code, own name and number of speakers in `sprachen/register.json`.
2. Create `sprachen/shop/<code>.json` and `sprachen/siegel/<code>.json`, following the German file.
3. Run `node ci/sprachen.mjs --write`. The shop and the seal page then offer the language.

For the administration, copy `sprachen/admin/vorlage.json` to `sprachen/admin/<code>.json` and translate the values. The keys stay English. Once the file is complete, the language appears in the selection after `--write`.

## How the language is chosen

* **Shop:** `?lang=<code>` in the address, otherwise the browser languages, otherwise German. `no` and `nn` give Norwegian (Bokmål), `cnr` and `sh` give Serbian. The choice is kept only in the address. There is no cookie and no storage in the browser.
* **Seal page:** one file per language, `index.html` is German, next to it `index.en.html` and so on.
* **Administration:** selection list at the top of the page or `?lang=<code>`, German if not given. The open view is kept when the language changes.
* **Programs:** `PPC_LANG=en` switches the output to English. German stays the default because existing jobs read the German messages.
* **Admin API:** answers contain `error` and `hint` in English next to `fehler` and `hinweis`.
* **Documents:** field `"sprache": "en"` in the document model. German if not given; the stored model then stays as before.

## Journal and seals

Translation happens only on output. Journal, database, hash contract and signed seals always contain the original texts and identifiers. Event types, API paths and JSON fields are not translated. `ci/db-test.sh` checks that the journal export with `PPC_LANG=en` stays byte for byte the same.

## Deployment to the server

New are `sprachen.js` in the web root of the shop (next to `index.html`, `lab.js`, `portal.js`) and `sprachen.js` in the web root of the administration (next to `index.html`, `admin.js`). The pages do not work without this file. The programs are called `core-0829` and `admin-0829`. For 0.8.31 it is enough to replace `index.html`, `sprachen.js`, `lab.js` and `admin.js` in the two web roots. The programs and the database stay the same.
