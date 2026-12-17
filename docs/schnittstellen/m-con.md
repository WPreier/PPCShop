# IF-11 · Übergabe von PPCShop an M-Con

Co-Autor: OpenAI Codex · 16.12.2026 · AP-12, vor Phase 1 · Vertrag zur Umsetzung, noch kein Versandclient

Maßgeblich für die Gegenseite sind [M-Con 0.2.8](https://github.com/WPreier/M-Con/blob/66e6e14/docs/API.md) und die [Client-Konfiguration](https://github.com/WPreier/M-Con/blob/66e6e14/internal/config/config.go). Basisadresse, Rückmelde-URL, erlaubte Absender, Zeitfenster und Schlüsselkennung in der jeweiligen Umgebung hinterlegen. M-Con-Adminzugriff ist für PPCShop nicht erforderlich.

## Versand und Status

1. AP-11 erzeugt im Commit des Fachvorgangs eine Aufgabe je Nachricht, Empfänger und Revision. Vorlagen für BEL-03–05, R-35 und die zweite Adresse bei A-ADM-07 getrennt prüfen. Bei Papierausnahme keine automatische Kundenmail auslösen. Keine Kontodaten oder Zugangstoken ins Journal übernehmen.
2. Nach Commit über TLS `POST /v1/messages` aufrufen. JSON mit `from` aus allowed_from, `to` als Liste mit einem Empfänger, `subject`, `text`, optional `html` und `attachments`. Je Anhang `filename`, `content_type`, `content_base64`. Belegdatei und freigegebene Fassung der Rechtstexte vor Versand anhand ihrer Hashes prüfen.
3. Die Standardwerte des Clients sind 20 Empfänger, 10 Anhänge und 10 MiB für max_message_bytes. Wirksam sind die konfigurierten Grenzwerte und das Limit des Eingangs. Größe des tatsächlich kodierten Requests inklusive Base64 und der erzeugten Mail prüfen. Grenzfälle unter, auf und über dem Limit gegen die Testinstanz ausführen. Unzulässige Größe erzeugt eine Aufgabe, niemals Anhänge still weglassen.
4. Signatur nach HMAC v2 mit zwingendem Header `X-MCon-Signature-Version: 2` sowie `X-MCon-Key`, `X-MCon-Timestamp`, `X-MCon-Nonce` und `X-MCon-Signature`. Für POST einen stabilen `Idempotency-Key` je Versandauftrag verwenden. Bei Wiederholung identische Nutzbytes und denselben Schlüssel, neue Nonce und neue Signatur. Keine neue Revision bei bloßer Zeitüberschreitung.
5. Bei 202 den Zustand lesen. `received` bedeutet Übergabe, `blocked` erfordert Klärung. 200 bei Wiederholung und `deduped` der ursprünglichen Nachricht zuordnen. 409 bedeutet widersprechender Inhalt, weitere Versuche sperren. ID und content_sha256 der erzeugten RFC822-Nachricht speichern. Letzterer unterscheidet sich vom Hash der JSON-Anfrage. Bei bekannter ID `GET /v1/messages/{id}` mit demselben Client signieren. Ohne ID nur innerhalb der bestätigten Idempotenzfrist identisch wiederholen, sonst manuell abgleichen.
6. Bei unklarer Rückmeldung übernimmt der Shop keine zweite SMTP-Zustellung. M-Con verantwortet den Transport. `POST /v1/messages/{id}/cancel` nur vor endgültiger Übernahme durch den Versandprozess nutzen und den tatsächlichen Endzustand abrufen.

## Rückmeldungen

Vorgeschlagener interner Empfänger in PPCShop ist `POST /intern/m-con/ereignisse`. URL vor Integration beidseitig festlegen. Webhook v2 gemäß obiger API mit Client, Event, Event-ID, Zeit, Endpoint und Bodyhash prüfen. Nur erwartete Clients und frische, gültig signierte Ereignisse akzeptieren. Eindeutigkeit über Client und Event-ID. Erst nach dauerhaftem Eingang positiv quittieren. Bei Ausfall über Statusabfrage nachholen.

| Ereignis | Wirkung |
|---|---|
| accepted | Übergabe protokollieren, keine Zustellbehauptung |
| sent | MAIL_ANGENOMMEN mit Mailhash, keine Aussage zum Posteingang |
| blocked, dead | Aufgabe mit Grund, alternativen Kontakt prüfen, Fristen unabhängig überwachen |
| cancelled | Abbruch dokumentieren, keine automatische Neuzustellung |

Ein späterer Bounce ist kein dokumentiertes Ereignis dieser API. Bis ein getrennter Rückkanal vereinbart ist, Rückläufer im überwachten Postfach einem Vorgang zuordnen und als Aufgabe behandeln. MAIL_ZUGESTELLT nur bei eigenständigem Zustellnachweis. Ein verspätetes accepted darf sent nicht zurücksetzen.

## Automatische Abnahme

IF-11 und MAIL-01 gegen echte isolierte M-Con-Instanz mit Mailpit als nachgeschaltetem SMTP-Ziel. Prüfen, dass ein Verbindungsabbruch nach Annahme mit gleicher Wiederholung genau eine Nachricht erzeugt. Anhänge und Rohmail aus der Testumgebung vergleichen. Unzustellbarkeit, doppelte und verspätete Ereignisse, blockierte Adresse und Statusabruf getrennt testen. Nur synthetische Empfänger. Produktive Erreichbarkeit, Vertrauensprüfung der TLS-Verbindung und Rückläuferbearbeitung vor Freischaltung separat abnehmen.
