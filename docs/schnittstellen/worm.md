# SV-03 WORM-Ablage über S3 Object Lock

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

## Offen (O-09, V-08)

Anbieter. Zwischenlösung: eigener Objektspeicher mit Object Lock auf den externen Servern (Kap. 40), z. B. ein S3-fähiger Speicher mit Object-Lock-Unterstützung; vor Stufe 0 prüfen.
