# SV-02 Zeitstempel nach RFC 3161

Vertrag zwischen `ppc-ledger zeitstempeln` und einem Zeitstempeldienst. Ziel: qualifizierter elektronischer Zeitstempel nach eIDAS (Verordnung (EU) Nr. 910/2014, Art. 41/42) eines Vertrauensdiensteanbieters von der EU-Vertrauensliste (V-39). Provisorisch akzeptiert von `tsa-sim` (ShopTest 0.2.0). Code: `crates/ppc-zeitstempel`.

## Anfrage

* `POST <PPC_TSA_URL>`, `Content-Type: application/timestamp-query`, Körper `TimeStampReq` (DER) nach RFC 3161 Abschnitt 2.4.1.
* `messageImprint`: SHA-256 über die signierten Bytes des Tagessiegels (also der Siegel-Hash, der auch als `vorgaenger` im nächsten Siegel steht).
* `nonce`: 64 Bit Zufall; `certReq` = true; keine `reqPolicy` (Anbieterrichtlinie).
* Antwort `Content-Type: application/timestamp-reply`, höchstens 64 KiB.

## Prüfung durch PPCShop (alles muss stimmen)

1. `status` = granted (0) oder grantedWithMods (1).
2. Token ist CMS `SignedData` mit `eContentType` id-ct-TSTInfo (1.2.840.113549.1.9.16.1.4) und genau einer Signatur.
3. `messageImprint` und `nonce` gleich der Anfrage.
4. Signierte Attribute `contentType` und `messageDigest` vorhanden und passend; Signatur über die DER-Menge der signierten Attribute.
5. Signaturzertifikat: Erweiterung Extended Key Usage **kritisch** und **nur** `timeStamping` (1.3.6.1.5.5.7.3.8, RFC 3161 Abschnitt 2.3), gültig zu `genTime`, ausgestellt von einem Vertrauensanker aus `PPC_TSA_ANKER`.
6. Unterstützt: ECDSA P-256/P-384, RSA PKCS#1 v1.5 und RSA-PSS (ab 2048 Bit) mit SHA-256/384/512.

## Ablage

* Datenbank: `journal.zeitstempel` (je Siegel genau einer, unveränderlich; `journal.zeitstempel_ablegen` prüft Siegelnummer und Hash).
* Dateien: `siegel-NNNNNN.tsr` (DER-Token) neben dem Siegel, auf der Siegelseite und im WORM.
* Prüfung durch Dritte: `openssl ts -verify -data <signierte Bytes> -in siegel-NNNNNN.tsr -token_in -CAfile <anker.pem>`.

## Fehlerfälle

Kein Zeitstempel → das Siegel bleibt gültig, der Lauf meldet den Fehler und holt beim nächsten Lauf nach (Siegel ohne Zeitstempel werden der Reihe nach gestempelt). Die WORM-Ablage wartet auf den Zeitstempel (außer `PPC_WORM_OHNE_ZEITSTEMPEL=1`).

## Offen für den echten Anbieter (V-39)

Anmeldung beim Anbieter (Benutzer/Passwort oder Client-Zertifikat), Preis je Stempel (rund 365 Stempel im Jahr), Vertrauensanker von der EU-Vertrauensliste, Verfügbarkeit.
