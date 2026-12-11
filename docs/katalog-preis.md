# Katalog und Preise (Version 0.5.0)

Modulwoche 4 nach ShopPlan Kap. 17, umgesetzt nach Kap. 05 (Schemas), Kap. 07 (Import, Kalkulation, Schutzregeln), Kap. 35 (Staffelpreise SV-09), Kap. 47 (A-25, A-26, O-94) und Kap. 48 §4 (Lieferantenkategorien, O-99).

Mengengerüst (Wolfgang Preier, 5.12.2026): bis 1000 Artikel mit je bis zu 10 Bildern und einer 3D-Ansicht, bis 10 Preisupdates je Tag von Distributoren. Der Datenbanktest `mengengeruest_1000_artikel_10_updates` spielt genau das durch: 1000 Artikel, 10 Preislisten mit je 1000 Zeilen, 10 000 veröffentlichte Preise, Journal-Kette geprüft. Auf dem Entwicklungsrechner dauern die 10 Läufe zusammen rund 35 Sekunden.

## Bausteine

| Crate | Inhalt |
|---|---|
| `ppc-preis` | reine Rechenregeln, ganzzahlig, ohne Datenbank: `kalkulation` (effektiver EK, Gestehungspreis, Aufschlag, Produkt- und Gruppenrabatt, Mindestaufschlag, Rundung), `kondition` (Endpreis an der Kasse, Staffel ab 11 Stück, höchster Kundenrabatt, Aktion, Zahlart, 30-Tage-Tiefstpreis), `schutz` (±5 % gegen den Referenzpreis, Preissprung, O-94), `quelle` (Lieferantenwahl nach Kategorie, Termin und Preis) |
| `ppc-katalog` | `artikel` (Artikel, Hersteller nach GPSR Art. 19, Gruppen), `medien` (Bilder und 3D-Ansicht), `feed` (Preislisten), `db` (Abläufe mit Datenbank und Journal), Programm `ppc-feed` |
| `ppc-core` | neue Befehle `preise-berechnen <lieferant>` und `preisfristen` |

Auf vorhandenem Code aufgebaut statt doppelt: GTIN-Prüfung und Herstellerangaben als CCE-Akteur kommen aus `ppc-cradipa`; die Preisfreigabe bucht über `ppc_db::protokoll::admin_aktion_buchen` (Stufe 3 mit IT-Ticket).

## Beträge

| Größe | Einheit | Beispiel |
|---|---|---|
| Einkauf, Kalkulation (`*_e4`) | Zehntausendstel Euro | 12,3456 € = `123456` |
| Verkaufspreise (`*_cent`) | Cent | 129,90 € = `12990` |
| Prozentsätze (`*_bp`) | Basispunkte | 20 % = `2000` |

Kein Gleitkomma (Kap. 40, Clippy `float_arithmetic = deny`). Im Journal stehen Beträge als Zeichenkette.

## Datenbank (Migration 0007)

| Schema | Tabellen |
|---|---|
| `katalog` | `hersteller`, `artikelgruppe` (Kalkulationsregel, Rundung, USt), `artikel` (`A-000001`, GTIN, MPN, Abweichungen von der Gruppe, Zoll und Paketabgabe je Einheit, Status `entwurf`/`aktiv`/`ausgelaufen`), `medium` |
| `einkauf` | `lieferant` (Kategorie 100/200/300, Feed-Intervall, Transport je Einheit, Format), `kategorie_artikel` (abweichende Kategorie je Artikel), `lauf`, `angebot` (Staging), `zuordnung` |
| `preis` | `aktuell` (Version, Brutto, Netto, Referenzpreis, bestellbar), `verlauf`, `vorschlag`, `staffel` |

Grenzen in der Datenbank selbst: Bildposition 1 bis 10 als Teil des Primärschlüssels, 3D-Ansicht nur Position 1 und nur GLB; Staffel erst ab 11 Stück; je Artikel höchstens ein offener Vorschlag. Jede Preisänderung meldet sich mit `NOTIFY ppc_preis, '<artikelnummer>:<version>'`, damit ppc-core den Preis-Cache leert.

Rollen: `ppc_feed` (neu) darf nur Lieferanten lesen und das Staging schreiben (`einkauf.lauf`, `einkauf.angebot`) und bucht seine Läufe im Journal; Katalog und Preise sieht es nicht. `ppc_core` pflegt Katalog, Zuordnungen und Preise, schreibt aber kein Staging. Preise, Verlauf, Vorschläge und Läufe löscht niemand.

Neue Ereignistypen, alle `nur_information`: `ARTIKEL_ANGELEGT`, `ARTIKEL_GEAENDERT` (Medien-Hashes in `doc_sha256`, damit im Tagessiegel), `PREISLISTE_EINGELESEN` und `PREISLISTE_VERWORFEN` (Datei-Hash in `doc_sha256`), `ZUORDNUNG_BESTAETIGT`, `PREIS_VORGESCHLAGEN`, `PREIS_VERWORFEN`, `BESTELLBARKEIT_GEAENDERT`. `PREIS_VEROEFFENTLICHT` gab es schon.

## Medien

Bis zu 10 Bilder (AVIF, WebP, JPEG, PNG; höchstens 10 MiB, jede Kante 200 bis 10 000 Pixel) und eine 3D-Ansicht (glTF-Binär 2.0, höchstens 50 MiB). Das Format wird aus den ersten Bytes erkannt, nicht aus Dateiname oder MIME-Angabe; SVG, GIF, PDF und Ähnliches werden abgelehnt. Ein Alternativtext ist Pflicht (Barrierefreiheit). Die Dateien liegen inhaltsadressiert als `medien/<sha256>.<endung>`.

## Ablauf A-25: Preisliste bis Veröffentlichung

```text
ppc-feed einlesen <lieferant> <datei>        (Rolle ppc_feed)
  → Format aus einkauf.lieferant, Datei-Hash, Plausibilität
  → übernommen: Angebote ins Staging, PREISLISTE_EINGELESEN       Exit 0
  → verworfen:  nichts übernommen, alter Stand gilt, PREISLISTE_VERWORFEN   Exit 3
ppc-core preise-berechnen <lieferant>       (Rolle ppc_core)
  je aktivem Artikel mit bestätigter Zuordnung:
  → Lieferantenwahl (Kap. 48 §4.2) → Kalkulation → Schutzregel
  → unverändert | veröffentlicht (PREIS_VEROEFFENTLICHT) | Vorschlag (PREIS_VORGESCHLAGEN)
```

**Format der Preisliste** (`einkauf.lieferant.format`, JSON): Trennzeichen (Standard `;`), Dezimalzeichen (Standard `,`), Zeichensatz `utf-8` oder `windows-1252`, Spaltennamen für Händlernummer, EK netto und Bestand (Pflicht) sowie GTIN, Herstellernummer, Bezeichnung, Lieferzeit, Zuschläge und Währung (wahlweise).

```json
{"spalten": {"haendlernummer": "Artikelnr", "ek_netto": "EK", "bestand": "Lager",
             "gtin": "EAN", "mpn": "Herstellernr", "lieferzeit_tage": "Lieferzeit"}}
```

**Ganzer Lauf verworfen**, wenn: Spalte fehlt, Pflichtfeld leer, Betrag unlesbar oder negativ, negativer Lagerstand, Händlernummer doppelt, Währung nicht EUR, kein UTF-8, mehr als 200 000 Zeilen oder 64 MiB, keine Zeile, oder weniger als halb so viele Zeilen wie im letzten übernommenen Lauf („Datei deutlich kleiner als üblich“). Eine ungültige GTIN hält den Lauf nicht an; die Zeile wird ohne GTIN übernommen und als Hinweis gemeldet.

**Zuordnung:** `zuordnungen_vorschlagen` legt unbestätigte Zuordnungen an, wo GTIN oder Herstellernummer zu genau einem Artikel passt. Zählen tun nur bestätigte (`ZUORDNUNG_BESTAETIGT`).

**Lieferantenwahl:** Kandidaten sind nicht gesperrte Lieferanten mit bestätigter Zuordnung, Bestand > 0 oder bestätigter Lieferzeit und einer Meldung, die nicht älter ist als das doppelte Feed-Intervall (IMP-03). Zuerst die beste Kategorie, darin der niedrigste effektive EK (für die Kalkulation ohne Termin). Gibt es keinen Kandidaten, wird ein veröffentlichter Preis „derzeit nicht bestellbar“ (Sperrgrund `keine_quelle`) und mit dem nächsten passenden Lauf wieder bestellbar.

**Kalkulation:** wie Kap. 07, Bruttopreis immer aufgerundet; Rundung je Artikelgruppe: `neun90` (…9,90, Standard laut Plan), `komma90` (…,90) oder `cent`. **Entschieden 10.12.2026:** Zubehör und andere günstige Artikel bekommen eine eigene Gruppe mit `komma90`, damit z. B. ein Kabel um 3,20 € nicht 9,90 € kostet. Wird der Mindestaufschlag unterschritten, wird auf den Mindestpreis angehoben.

**Schutzregel:** automatisch nur, wenn der neue Bruttopreis höchstens 5 % vom zuletzt manuell freigegebenen Referenzpreis abweicht, der Mindestaufschlag hält und keine Anomalie vorliegt (Preis 0, Sprung über 20 % gegen den aktuellen Preis, entschieden von Wolfgang Preier am 10.12.2026). Der erste Preis eines Artikels ist immer ein Vorschlag. Derselbe Vorschlag wird nicht zweimal angelegt; ein neuer ersetzt den offenen, die 24-h-Frist läuft aber ab dem ersten weiter.

## Ablauf A-26: Freigabe

`vorschlag_freigeben` und `vorschlag_verwerfen` verlangen Admin-Stufe 3 (Passkey oder Freigabesitzung) und buchen `ADMIN_AKTION` mit IT-Ticket. Ein freigegebener Preis wird veröffentlicht und zum neuen Referenzpreis. `ppc-core preisfristen` (stündlich per Timer, kommt mit dem Betrieb) setzt nach 24 h ohne Entscheidung Artikel auf „vorübergehend nicht bestellbar“, wenn der alte Preis mit dem neuen Einkaufspreis den Mindestaufschlag nicht mehr hält (O-94). Verwerfen lässt den alten Preis stehen; hält er den Mindestaufschlag nicht, bleibt der Artikel gesperrt, bis ein neuer Lauf einen passenden Preis bringt.

## Kasse

`ppc_preis::kondition::endpreis` rechnet Staffel → Kunde (höchster Rabatt gewinnt) → Aktion → Mindestaufschlag → Zahlart. Ein Zahlart-Aufschlag ist nicht möglich (§ 56 Abs 3 ZaDiG 2018). `preis_lesen` liefert den 30-Tage-Tiefstpreis für Streichpreise (§ 9a PrAG). Kundenkonditionen und Zahlart-Rabatte bekommen ihre Tabellen mit dem Kundenmodul.

## Abweichungen und Auslegungen

* **IMP-02** („Lauf angehalten, Vorschlag, alter Preis gilt“): Ein Preissprung hält nicht den ganzen Lauf an, sondern führt für den betroffenen Artikel zu einem Vorschlag; die übrigen Artikel laufen normal weiter. Ganz angehalten wird ein Lauf bei Fehlern in der Datei (Kap. 07 „Plausibilität“, A-25 FE).
* **Sprungschwelle** 20 % gegen den aktuellen Preis, nach oben wie nach unten; darüber immer manuelle Freigabe (Wolfgang Preier, 10.12.2026; in 0.5.0 waren es 30 %). Weil schon ab 5 % gegen den Referenzpreis ein Vorschlag entsteht, ist der Sprung vor allem ein eigener Grund in der Admin-App („Preissprung“) und gilt auch dann, wenn der Referenzpreis noch nahe liegt.
* **PRE-01** („drei Preisschritte à +4 %, dritter Schritt über 5 %“): Schon der zweite Schritt liegt mit +8,16 % über 5 % gegen den Referenzpreis. Der Test prüft die Regel, wie Kap. 07 sie beschreibt.
* **Feed-Intervall** als Minuten (`intervall_min`, 5 bis 10 080).
* Zoll und Paketabgabe stehen je Artikel, Transport je Lieferant.

## Offen in Modulwoche 4

* Abruf der Preislisten über HTTPS, SFTP und REST mit systemd-Timer je Lieferant und Rohdatei-Archiv; dafür braucht es die Zugänge und Formate der Distributoren (V-10). Heute liest `ppc-feed` eine Datei.
* Weitere Formate: XML, JSON, EDIFACT PRICAT; der „zweite Feed“ aus dem Plan kommt mit dem echten Format des zweiten Distributors und dem virtuellen Distributor in ShopTest.
* Kompatibilitätsmerkmale (KOM-01), Läger und Lagerorte (SV-16), Lagerregel je Artikel: in 0.6.0 umgesetzt ([lager-kompat.md](lager-kompat.md)). Offen: Lieferzeit-Historie, Zusatzleistungen je Gruppe (SV-17).
* Pflichtangaben-Felder (Warnhinweise, Energieetikett, Batterie usw.) kommen mit der Herstellerakte (H1) und gehen über `ppc-cradipa` an CRADiPa.
* Offener Punkt mit IT-Ticket für jeden Vorschlag (Seite „Offene Punkte“, Kap. 48) kommt mit dem Aufgabenmodul; bis dahin steht der Vorschlag in `preis.vorschlag` und im Journal.
* Umsatzsteuer je Bestimmungsland (OSS) für Privatkunden in der EU.
