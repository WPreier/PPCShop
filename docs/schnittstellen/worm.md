# SD-03 WORM-Ablage über S3 Object Lock

Vertrag zwischen `ppc-ledger worm-ablegen` und einem S3-kompatiblen Objektspeicher mit Object Lock. Provisorisch akzeptiert von `worm-sim` (ShopTest 0.2.0). Code: `crates/ppc-worm`.

## Voraussetzungen beim Speicher

* Bucket mit **Versionierung** und **Object Lock** (bei der Anlage eingeschaltet).
* Zugang nur für PPCShop: Rechte `s3:PutObject`, `s3:GetObject`, `s3:GetObjectRetention`, `s3:ListBucket`; **kein** `s3:DeleteObject`, **kein** `s3:BypassGovernanceRetention`.
* Anmeldung AWS Signature Version 4 (Kopf `Authorization`, `x-amz-date`, `x-amz-content-sha256`), Pfadstil `https://<endpunkt>/<bucket>/<schlüssel>`.

## Ablage je Siegel

| Objekt | Inhalt |
|---|---|
| `siegel/siegel-NNNNNN.json` | das Siegel |
| `siegel/siegel-NNNNNN.tsr` | der Zeitstempel (wenn vorhanden) |

Je Objekt: `PUT` mit `x-amz-object-lock-mode: COMPLIANCE`, `x-amz-object-lock-retain-until-date` = Beginn des 1. Jänners im **8. Jahr** nach dem Siegeljahr (7 volle Folgejahre, § 132 BAO), `x-amz-checksum-sha256` und `x-amz-meta-ppc-sha256`.

## Regeln

1. Vorher `HEAD`: gibt es das Objekt mit gleichem SHA-256, gilt es als abgelegt (Wiederholung ohne Doppel). Anderer Inhalt → Fehler, nichts wird überschrieben.
2. Nach dem `PUT` erneut `HEAD`: Modus COMPLIANCE und Sperrfrist mindestens wie verlangt, sonst Fehler (Störung `sperre_vergessen`).
3. Gebucht wird im Journal als Veröffentlichung `art = worm`, `ziel = worm:<bucket>/<schlüssel>@<version>`.

## Fehlerfälle

503/SlowDown oder Zeitüberschreitung → nächster Lauf. Fehlende Sperre → Alarm, Siegel gilt als nicht im WORM.

## D4 · Entscheidung vom 17.12.2026 (O-09, V-08)

Co-Autor: OpenAI Codex

Der bisherige Adapter beschreibt ein einzelnes Ziel. Künftig zuerst lokal in MinIO speichern. Dauerhaften Kopierauftrag an einen EU-Anbieter mit Object Lock COMPLIANCE für mindestens sieben Jahre anlegen. Das spätere Fristende aus sieben Jahren ab Speicherung, obiger Kalenderregel und längeren Fachfristen verwenden. Beide Versionen und Prüfwerte getrennt festhalten. Gleicher Hash allein genügt bei Wiederholung nicht. Erst nach Rücklesen und Bestätigung von Hash, Modus und Frist der externen Version ist das Archiv vollständig. Rückstand alarmieren und nachholen. Anbieter, zweite Anbindung, Löschprobe und Wiederherstellung aus der EU-Kopie sind offen.
