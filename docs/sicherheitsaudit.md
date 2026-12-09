# Sicherheitsaudit und Sicherheitsbericht (CRA)

Stand 0.3.1 (9.12.2026). Grundlage: Cyber Resilience Act, Verordnung (EU) 2024/2847, Anhang I (grundlegende Anforderungen) und Art. 14 (Meldepflichten, ab 11.9.2026), ShopPlan Kap. 29, 32 und 46. Dasselbe Verfahren gilt für `ppc-sealservice`.

## 1 Zwei Ebenen

| Ebene | Was | Wann | Wo online |
|---|---|---|---|
| **Sicherheitsbericht** (automatisch) | Komponenten, Schwachstellen (RustSec), nicht gepflegte und zurückgezogene Pakete, Lizenzen, Geheimnissuche, eigene Bewertungen; Ampel GRÜN/ORANGE/ROT | wöchentlich (montags), nach jedem Merge in `main`, von Hand | Zweig [`sicherheitsberichte`](https://github.com/WPreier/PPCShop/tree/sicherheitsberichte): `aktuell.md`, Verlauf unter `berichte/JJJJ/` (Markdown + JSON); zusätzlich als Artefakt am CI-Lauf; später auf `/offen/` |
| **Sicherheitsaudit** (Mensch + Werkzeuge) | Prüfung gegen CRA Anhang I mit der Liste in Abschnitt 3, Selbstangriff (Kap. 32), Durchsicht der Bewertungen | vor jeder Stufe (Abnahme), vor jedem Release mit Sicherheitsbezug, mindestens jährlich | `sicherheit/audits/JJJJ-MM-TT.md` im Repository (öffentlich), Ergebnis im CHANGELOG |

## 2 Sicherheitsbericht

* Erzeugen: `ci/sicherheitsbericht.sh` (braucht `cargo-deny`), Ergebnis in `ziel/sicherheitsbericht/bericht.{md,json}`.
* Arbeitsablauf: `.github/workflows/sicherheitsbericht.yml` legt jeden Bericht auf dem Zweig `sicherheitsberichte` ab. Der Zweig wird nur ergänzt, nie umgeschrieben; die Git-Historie ist der Nachweis.
* Bewertungen: Jede Meldung bekommt in `sicherheit/bewertungen.toml` einen Status (`betroffen`, `nicht_betroffen`, `behoben`, `in_arbeit`) mit Begründung und Frist. Das ist die Grundlage für VEX (Kap. 46).
* Ampel und Fristen:

| Ampel | Bedeutung | Frist |
|---|---|---|
| GRÜN | nichts offen | – |
| ORANGE | unbewertete Hinweise (nicht gepflegt, zurückgezogen) oder Lizenzfehler | bewerten binnen 7 Tagen |
| ROT | offene oder unbewertete Schwachstelle, Geheimnis im Repository | sofort; aktiv ausgenutzt → Frühwarnung an ENISA/CSIRT binnen 24 h, Meldung binnen 72 h (CRA Art. 14) |

## 3 Prüfliste für das Audit (CRA Anhang I)

| Nr. | Anforderung (Anhang I) | Nachweis in PPCShop |
|---|---|---|
| A-01 | keine bekannten ausnutzbaren Schwachstellen bei Auslieferung (Teil I 2 a) | Sicherheitsbericht GRÜN am Release-Commit |
| A-02 | sichere Grundeinstellung (Teil I 2 b) | keine Standardpasswörter; TLS 1.3, hybride Gruppen zuerst; Rückfall nur mit Schalter (0.1.1) |
| A-03 | Sicherheitsupdates, möglichst automatisch (Teil I 2 c) | Release-Zyklus Kap. 36; Update-Aufzeichnung |
| A-04 | Schutz vor unbefugtem Zugriff (Teil I 2 d) | Rollen in PostgreSQL, Admin-Stufen mit IT-Ticket (Migration 0003), HMAC-Anmeldung am Signierdienst |
| A-05 | Vertraulichkeit (Teil I 2 e) | TLS PQC zur DB, keine Geheimnisse im Repository (Geheimnissuche) |
| A-06 | Integrität (Teil I 2 f) | Journal mit Hash-Kette, Tagessiegel Ed25519 + ML-DSA-65, Zeitstempel, WORM, unabhängiges `ppc-verify` |
| A-07 | Datenminimierung (Teil I 2 g) | Kap. 39 Datenklassen und Löschung |
| A-08 | Verfügbarkeit, Widerstand gegen DoS (Teil I 2 h, i) | sedat-Eingang, Ratenbegrenzung, Ausfallmodell Kap. 40 |
| A-09 | Angriffsfläche klein (Teil I 2 j) | nur benötigte Dienste; systemd-Härtung der Einheiten |
| A-10 | Folgen von Vorfällen begrenzen (Teil I 2 k) | getrennte VMs (Signier-VM), Zwecke je Schlüssel |
| A-11 | Protokollierung sicherheitsrelevanter Vorgänge (Teil I 2 l) | Journal, Admin-Aktionen, Signierprotokoll |
| A-12 | Daten sicher löschen und übertragen (Teil I 2 m) | Kap. 39 |
| B-01 | Komponenten erfassen, SBOM (Teil II 1) | CycloneDX je Crate (`ci/lieferkette.sh`), eingebettete SBOM (cargo auditable) |
| B-02 | Schwachstellen zeitnah beheben (Teil II 2) | Ampel-Fristen oben |
| B-03 | regelmäßige Tests und Prüfungen (Teil II 3) | CI bei jedem Push, Sicherheitsbericht wöchentlich, Audit je Stufe |
| B-04 | behobene Schwachstellen veröffentlichen (Teil II 4) | Sicherheitshinweise und CSAF auf `/offen/` (Kap. 29) |
| B-05 | Regeln zur koordinierten Offenlegung (Teil II 5) | `SECURITY.md`, `security.txt` |
| B-06 | Kontaktadresse für Meldungen (Teil II 6) | `SECURITY.md` |
| B-07 | sichere Verteilung von Updates (Teil II 7) | signiertes Release-Manifest (offen, Woche 1), Prüfsummen |
| B-08 | Updates kostenlos und mit Hinweis (Teil II 8) | Update-Aufzeichnung, Kundeninformation |

Ergebnis je Punkt: erfüllt / teilweise / offen, mit Beleg (Commit, Test, Bericht). Offene Punkte gehen als Aufgaben in den Plan.

## 4 Vorlage für ein Audit

```
# Sicherheitsaudit <Produkt> <Version> – <Datum>
Prüfer: <Name>  ·  Commit: <hash>  ·  Sicherheitsbericht: <Link auf berichte/…>
| Nr. | Ergebnis | Beleg | Maßnahme / Frist |
| A-01 | … | … | … |
Selbstangriff (Kap. 32): durchgeführte Szenarien, Funde
Zusammenfassung und Freigabe
```
