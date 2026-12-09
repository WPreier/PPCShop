# SV-01 Signierdienst, Protokoll v1

Vertrag zwischen `ppc-ledger` (Client) und dem Signierdienst auf der Signier-VM (`ppc-signer dienst`). Provisorisch akzeptiert von `signier-sim` (ShopTest 0.2.0). Code: `crates/ppc-signer/src/{protokoll,dienst,client}.rs`.

## Transport

* HTTP/1.1 im Admin-Netz; TLS 1.3 vorgesehen (Clevis/Tang entsperrt den Schlüssel beim Start, O-32). Mit TLS gibt der Client die CA in `PPC_SIGNER_CA` an.
* Anfragekörper höchstens 64 KiB, sonst 413.

## Anmeldung je Anfrage

| Kopf | Inhalt |
|---|---|
| `PPC-Client` | Client-Kennung, z. B. `ppc-ledger` |
| `PPC-Zeit` | Unix-Sekunden; erlaubt sind ±120 s zur Uhr des Dienstes |
| `PPC-Nonce` | 32 Zeichen hex, Kleinbuchstaben; jede Nonce je Client nur einmal im Zeitfenster |
| `PPC-Signatur` | HMAC-SHA256 hex über die Zeile unten |

Signierte Zeile (Zeilenende `\n`, kein abschließendes):

```
PPC-SIGNER-v1
<METHODE>
<PFAD>
<client>
<zeit>
<nonce>
<sha256(körper) hex>
```

Das Geheimnis je Client hat mindestens 32 Bytes. Jeder Client hat eine Liste erlaubter Zwecke (`journal`, später `beleg`). Vergleich in konstanter Zeit.

## Endpunkte

| Methode, Pfad | Anmeldung | Antwort |
|---|---|---|
| `GET /v1/gesund` | nein | 200 `{"dienst": …}` |
| `GET /v1/schluessel` | ja | 200: Liste der öffentlichen Schlüssel der erlaubten Zwecke im Format `<id>.oeffentlich.json` (`id`, `zweck`, `ed25519`, `ml_dsa_65`, hex) |
| `POST /v1/journal-siegel` | ja, Zweck `journal` | 200: Siegel `{"siegel": <körper>, "ed25519": hex, "ml_dsa_65": hex}` |

Der Körper ist der Siegelkörper aus `ppc-siegel` (Felder `art`=`PPC-SIEGEL`, `version`=1, `nr`, `von_seq`, `bis_seq`, `letzter_hash`, `merkle_wurzel`, `anzahl_belege`, `erstellt`, `vorgaenger`, `schluessel`), unbekannte Felder sind verboten. Signiert werden `"PPC-SIEGEL" 0x00 0x01` und der Körper in RFC-8785-Form.

## Regeln des Dienstes

1. **Anschluss:** `nr` = letzte Nummer + 1, `von_seq` = letztes `bis_seq` + 1, `vorgaenger` = SHA-256 der signierten Bytes des letzten Siegels (beim ersten 64 Nullen). Sonst 409.
2. **Idempotenz:** derselbe Körper wie beim letzten Siegel liefert dasselbe Siegel noch einmal (200). So kann der Client nach einem Fehler beim Speichern in der Datenbank wiederholen, ohne dass der Dienst weiterzählt.
3. Der Dienst schreibt seinen Zustand (letztes Siegel) vor der Antwort dauerhaft.

## Fehlercodes

400 Körper ungültig · 401 Anmeldung fehlt/ungültig/Zeit/Nonce · 403 Zweck nicht erlaubt · 404 unbekannt · 409 kein Anschluss oder falscher Schlüssel · 413 zu groß · 500 interner Fehler.

## Pflichten des Clients

* Prüft jedes Siegel mit dem **konfigurierten** öffentlichen Schlüssel (`PPC_SIGNER_OEFFENTLICH`), nicht mit dem, den der Dienst meldet, und verlangt, dass der zurückgegebene Körper gleich dem gesendeten ist. Sonst wird nichts gespeichert (Störungen `falsche_signatur`, `anderer_koerper` im Simulator).
* Bei 5xx oder Zeitüberschreitung (30 s) später erneut mit demselben Körper.
