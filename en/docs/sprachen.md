> [German source](../../docs/sprachen.md)

# Languages

As of 0.8.29 · 23 December 2026 · implemented by Claude on behalf of Wolfgang Preier

## Which languages

Requirement: German and English stay. All living languages of the EU with more than one million native speakers are added, except Greek and Bulgarian. That makes 22 languages:

German, English, French, Italian, Spanish, Polish, Romanian, Dutch, Hungarian, Portuguese, Czech, Swedish, Slovak, Danish, Finnish, Croatian, Lithuanian, Slovene, Latvian, Estonian, Catalan and Galician.

* **Just above the limit:** Estonian has about 1.17 million native speakers worldwide, some of them outside Estonia.
* **Regional languages:** Catalan and Galician are not official languages of the EU but meet the requirement.
* **Extra in the shop:** Irish and Turkish were already there and stay. They do not meet the requirement: Irish has far fewer than one million native speakers, and Turkish is mainly an immigrant language in the EU.
* **Not included:** Maltese, Basque and Luxembourgish (below one million), dialects and regional languages without a uniform written form for user interfaces (for example Neapolitan, Sicilian, Bavarian), and languages that are present in the EU mainly through immigration or as a minority language without official status (for example Russian, Arabic, Ukrainian, Romani). The last point is an assumption and can be changed.

Sources: [Languages of Europe by number of speakers](https://en.wikipedia.org/wiki/List_of_languages_by_number_of_speakers_in_Europe), [Statistics Estonia](https://stat.ee/en/news/243-mother-tongues-spoken-estonia). The figures in `sprachen/register.json` are rounded values for Europe, worldwide for Estonian.

## What is translated

| Area | German, English | other languages |
|---|---|---|
| Test shop with customer account and invoice test | done | done, 20 more languages plus Irish and Turkish |
| Public page `/siegel/` | done | done, 20 more languages |
| Internal administration | done | prepared: template with all texts, no translation yet |
| Messages of the programs and the admin API | done | not planned |
| Documents (PDF, ebInterface, Factur-X, Peppol) | done | not planned, legal texts must be settled first |

The translations were made by an AI and have **not been reviewed by native speakers**. The texts must be reviewed before real sales start in a language. Product data, names and free text stay in the language in which they were entered. This repository does not yet contain terms and conditions or privacy texts in any language.

## Where the texts are

| File | Contents |
|---|---|
| `sprachen/register.json` | all languages with code, own name and number of speakers. `required` means: the language must be complete in the shop and on the seal page. |
| `sprachen/shop/<code>.json` | texts of the test shop |
| `sprachen/siegel/<code>.json` | texts of the seal page |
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

* **Shop:** `?lang=<code>` in the address, otherwise the browser languages, otherwise German. The choice is kept only in the address. There is no cookie and no storage in the browser.
* **Seal page:** one file per language, `index.html` is German, next to it `index.en.html` and so on.
* **Administration:** `?lang=en`, German if not given.
* **Programs:** `PPC_LANG=en` switches the output to English. German stays the default because existing jobs read the German messages.
* **Admin API:** answers contain `error` and `hint` in English next to `fehler` and `hinweis`.
* **Documents:** field `"sprache": "en"` in the document model. German if not given; the stored model then stays as before.

## Journal and seals

Translation happens only on output. Journal, database, hash contract and signed seals always contain the original texts and identifiers. Event types, API paths and JSON fields are not translated. `ci/db-test.sh` checks that the journal export with `PPC_LANG=en` stays byte for byte the same.

## Deployment to the server

New are `sprachen.js` in the web root of the shop (next to `index.html`, `lab.js`, `portal.js`) and `sprachen.js` in the web root of the administration (next to `index.html`, `admin.js`). The pages do not work without this file. The programs are called `core-0829` and `admin-0829`.
