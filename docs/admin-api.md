# Admin-API (`ppc-admin`)

## Browsersitzung · 0.8.18 · Co-author OpenAI Codex

Der Browser verwendet X-PPC-Admin: 1 und ein auf den Host begrenztes Sitzungscookie (__Host-ppc-admin, Secure, HttpOnly, SameSite=Strict, Path=/). Er erhält kein Bearer-Token im JSON. Beim Neuladen prüft GET /api/v1/ich die laufende Sitzung und stellt den ausgewählten Bereich wieder her. Ungespeicherte Eingaben bleiben nicht erhalten. Standardmäßig nach 30 Minuten Inaktivität oder spätestens nach zwölf Stunden ist eine erneute Anmeldung erforderlich. Auf geteilten Geräten abmelden. Separate API-Clients können weiterhin Bearer-Token verwenden.

## Entscheidung vom 20.12.2026 · Co-Autor OpenAI Codex

Administratoren verwalten Zugänge interaktiv an der Serverkonsole oder per SSH mit Terminal. Dafür ist der berechtigte Wechsel zum Dienstkonto erforderlich. Die Weboberfläche bleibt für die Kontenverwaltung schreibgeschützt. Nur die Bindung eines vorher genehmigten Passkeys per Einmalcode bleibt im Browser möglich. Die dritte Fehlanmeldung sperrt zehn Minuten. Die zehnte Sperre bleibt bis zur manuellen Freigabe bestehen und erzeugt eine Mail- und Ticketaufgabe. [Betriebsanleitung](https://github.com/WPreier/PPCShop/blob/main/docs/console.md). Ältere Webfreigaben für Konten und Passkeys sind historisch. Die übrigen Fachfreigaben bleiben getrennt zu behandeln.

Stand 11.12.2026, Arbeitspaket AP-3 (Modulwoche 5, Teil a). ShopPlan Kap. 13 (Sicherheit, Admin-MCP), Kap. 14, Kap. 41 Abschnitt 4 (vier Admin-Stufen, O-82), Kap. 48 §2.3 (IT-Ticket je Admin-Aktion), O-30 (nur Büronetz).

`ppc-admin` ist ein eigener Dienst. Die Admin-App (WPF) und später der Admin-MCP sprechen nur mit ihm. Dieser Stand enthält den **Kern**: Anmeldung mit Passkey, Sitzungen, Stufenprüfung, Vorgänge der Stufe 4 und die Verwaltung der Admin-Zugänge selbst. Die Fachendpunkte (Katalog, Preise, Läger, Kunden, Aufträge, Journal lesen) folgen in AP-6 und nutzen dieselbe Prüfung.

## Aufbau

| Teil | Datei | Inhalt |
|---|---|---|
| WebAuthn | `src/webauthn.rs`, `src/cbor.rs`, `src/b64.rs` | Prüfung von Registrierung (§7.1) und Anmeldung (§7.2) nach W3C WebAuthn Level 3 auf AWS-LC; strenger CBOR-Leser |
| Stufen | `src/stufe.rs` | vier Stufen, alle Fristen als Konstanten |
| Büronetz | `src/netz.rs` | Netze in CIDR, Prüfung der TCP-Absenderadresse |
| Dienst | `src/dienst.rs` | Endpunkte, je Anfrage eine Datenbanktransaktion |
| Programm | `src/main.rs` | `ppc-admin dienst`, `ppc-admin bootstrap <konto> <name>` |
| Datenbank | `migrationen/0010_admin_zugang.sql` | Schema `admin` |

## Die vier Stufen

| Stufe | Beispiele | Was der Dienst verlangt | Journal |
|---|---|---|---|
| 1 Lesen | `GET /v1/ich`, `/v1/konten`, `/v1/vorgaenge`, `/v1/offene-punkte` | Sitzung (Passkey), Leerlauf 30 min (ShopLab optional 120 min), höchstens 12 h; oder Maschine mit Protokoll v1 | – |
| 2 Ändern | Anzeigename, Vorgang abbrechen | Sitzung | ADMIN_AKTION, Bestätigung `keine` |
| 3 Kritisch | Konto sperren, Passkey widerrufen | **Einzelbestätigung** mit Passkey für genau diese Anfrage (Kopf `PPC-Bestaetigung`) **oder** offene **Freigabesitzung** (≤ 15 min) | ADMIN_AKTION, `passkey` bzw. `freigabesitzung` |
| 4 Höchste | neues Konto, weiterer Passkey, Entsperren, Stufe ändern | Vorgang anlegen in der Freigabesitzung → Bestätigung am **zweiten Gerät** mit **Hardware-Schlüssel** eines Kontos der Stufe 4 → Ausführung frühestens **24 h** danach, wieder in einer Freigabesitzung | ADMIN_AKTION, `transaktionsbestaetigung` |

Jedes Konto hat eine **höchste Stufe** (1 bis 4). Eine Aktion über dieser Stufe wird mit 403 abgelehnt. So lassen sich spätere Rollen (Verwaltung, Zustellung, Buchhaltung nur lesen, Technik; Kap. 13 Punkt 5) abbilden.

Jede schreibende Aktion verlangt einen **Grund** (1 bis 2000 Zeichen) und nimmt eine **IT-Ticket-ID** an (`it_ticket_id`, Kap. 48 §2.3). Beides steht in `journal.admin_aktion`.

### Stufe 4 im Ablauf

1. Admin-PC: `POST /v1/bestaetigung/start` mit `{"art":"freigabesitzung"}`, Passkey, `…/abschluss` → Freigabe 15 min.
2. Admin-PC: `POST /v1/vorgaenge` mit Aktion, Inhalt, Grund, IT-Ticket. Der Server legt den Vorgang **unveränderbar** fest (kanonisches JSON, SHA-256) und gibt einen Anzeige-Link zurück (Zufall, nur sein Hash wird gespeichert). Die interne Weboberfläche zeigt den Link zum Übertragen auf das zweite Gerät. Ein QR-Code ist geplant (Co-Autor OpenAI Codex).
3. Zweites Gerät (Handy-Browser): `GET /v1/vorgang/{id}/anzeige?k=…` zeigt Aktion und Inhalt **so, wie der Server sie gespeichert hat**, und liefert eine Challenge, die aus Kennung, Vorgang, Inhalts-Hash und Zufall abgeleitet ist. Erlaubt sind nur Hardware-Schlüssel von Konten der Stufe 4.
4. Zweites Gerät: `POST /v1/vorgang/{id}/bestaetigen` mit der Assertion. Der Vorgang ist `bestaetigt`, ausführbar ab jetzt + 24 h; eine Mitteilung an die zweite Adresse wird angelegt (`admin.mitteilung`; Versand mit M-Con kommt später).
5. Nach 24 h, Admin-PC in einer neuen Freigabesitzung: `POST /v1/vorgaenge/{id}/ausfuehren`. Der Inhalt wird erneut geprüft und ausgeführt. Bis dahin kann jeder Admin den Vorgang mit `…/abbrechen` stoppen. Sperren eines Kontos bricht dessen offene Vorgänge ab.

Fristen: bestätigen binnen 1 h, danach 7 Tage ausführbar.

### Erstzugang

Ohne Passkey gibt es keine Transaktionsbestätigung. Darum legt `ppc-admin bootstrap <konto> <name>` **auf dem Server** das erste Konto mit Stufe 4 an und gibt einen Einrichtungscode aus (24 h, einmal). Das geht nur, solange **kein** Konto einen gültigen Passkey hat. Gebucht wird ADMIN_AKTION `admin.einrichten` mit Stufe 4 und Bestätigung `server_konsole`. Migration 0010 erlaubt diesen Wert **nur** für diese Aktion.

Mit dem Code registriert die Admin-App den Passkey: `POST /v1/passkey/registrierung/start` → `navigator.credentials.create` bzw. `WebAuthNAuthenticatorMakeCredential` → `…/abschluss`. Ereignis `ADMIN_PASSKEY_REGISTRIERT` (nur Information, Pseudonym des Schlüssels).

Weitere Passkeys und Konten entstehen nur über Vorgänge der Stufe 4 (`admin.passkey_hinzufuegen`, `admin.konto_anlegen`). Deren Ausführung liefert einen neuen Einrichtungscode.

## Sicherheit im Dienst

* **Nur Büronetz** (O-30): Anfragen von Adressen außerhalb von `PPC_ADMIN_NETZE` bekommen 403, auch `/v1/gesund`. Maßgeblich ist die TCP-Absenderadresse, nie `X-Forwarded-For`.
* **Passkeys:** UP und UV Pflicht; RP-ID-Hash, Origin, Typ, Challenge, `crossOrigin` geprüft; Verfahren ES256, EdDSA, RS256 (2048 bis 4096 Bit). Zähler, der nicht steigt, wird abgelehnt (geklonter Schlüssel). Jede Challenge gilt 5 min und **einmal**, auch ein Fehlversuch verbraucht sie.
* **Fehlversuche:** 5 abgelehnte Anmeldungen eines Kontos in 15 min sperren weitere Versuche für den Rest des Fensters (429). Alle Versuche stehen in `admin.anmeldung` (unveränderlich). Der Client erfährt nur „Anmeldung abgelehnt“, den Grund nur das Protokoll. Unbekannte Konten bekommen dieselbe Antwort wie bekannte.
* **Sitzungen:** Token 32 Byte Zufall, nur sein SHA-256 liegt in der Datenbank. Sperre, Widerruf des Passkeys, Leerlauf und Höchstdauer beenden die Sitzung; der Grund bleibt gespeichert.
* **Einzelbestätigung (Stufe 3):** Die Challenge ist an SHA-256 über das kanonische JSON `{"pfad":…, "koerper":…}` gebunden. Eine Bestätigung für eine andere Anfrage, ein zweites Mal oder nach 5 min gilt nicht.
* **Maschinen (Protokoll v1):** Köpfe und Signierzeile wie SD-01 (`docs/schnittstellen/signierdienst.md`), Protokollkennung `PPC-ADMIN-v1`, Zeitfenster 120 s, Nonce einmal. Maschinen dürfen **nur Stufe 1** (Kap. 13: ändernde Werkzeuge des Admin-MCP nie ohne Passkey).
* **Rechte:** Der Dienst meldet sich als `ppc_core` an. `ppc_verify` liest Konten, Schlüssel (öffentlich), Vorgänge und Anmeldeprotokoll, aber keine Sitzungs- und Einrichtungs-Hashes. Konten, Passkeys und Vorgänge werden nie gelöscht.
* **Antworten:** `Cache-Control: no-store`, `X-Content-Type-Options: nosniff`; Anfragen über 64 KiB → 413.

## Auslegungen (bestätigt)

Alle sieben Auslegungen hat Wolfgang Preier am 16.12.2026 um 00:52 bestätigt.

| Nr. | Auslegung | Warum |
|---|---|---|
| A-ADM-01 | Erstzugang über die Server-Konsole mit Bestätigung `server_konsole`, nur solange kein gültiger Passkey existiert | Ohne Passkey ist Stufe 4 nicht erfüllbar; wer an die Konsole kommt, hat ohnehin vollen Zugriff |
| A-ADM-02 | Eigene WebAuthn-Prüfung auf AWS-LC statt `webauthn-rs` (von Wolfgang am 11.12.2026 bestätigt). Attestierung wird gelesen, aber **nicht gegen FIDO MDS3 geprüft**; „Hardware-Schlüssel“ = Flag BE = 0 | `webauthn-rs` ist MPL-2.0 (nicht in `deny.toml`) und bringt rund 200 Crates. Ein falsch gemeldetes BE ist begrenzt, weil jeder neue Schlüssel selbst Stufe 4 braucht. MDS3-Prüfung als eigener Schritt später |
| A-ADM-03 | Fristen: Sitzung höchstens 12 h, Challenge 5 min, Einzelbestätigung 5 min, Vorgang binnen 1 h bestätigen, danach 7 Tage ausführbar, Einrichtungscode 24 h, Sperre nach 5 Fehlversuchen in 15 min | Kap. 41 nennt nur 30 min Leerlauf, 15 min Freigabe und 24 h Wartezeit |
| A-ADM-04 | Konto sperren und Passkey widerrufen sind **Stufe 3** (sofort), Entsperren ist **Stufe 4** | Sperren muss bei Verlust schnell gehen; Entsperren öffnet wieder einen Zugang wie ein neuer |
| A-ADM-05 | Bestätigen darf jedes Konto der Stufe 4 mit Hardware-Schlüssel, auch das anlegende | Derzeit nur eine Person; „zweite Person“ (Kap. 13 Punkt 4) kommt mit mehreren Admins |
| A-ADM-06 | TLS 1.3 mit X25519MLKEM768 vor `ppc-admin` ist noch nicht gebaut: der Dienst lauscht per HTTP auf `127.0.0.1:8095` (Vorgabe) | Wie beim Signierdienst offen (Woche 2 Rest); vor Stufe 0 nötig |
| A-ADM-07 | Mail an die zweite Adresse bei Stufe 4 wird nur als `admin.mitteilung` angelegt | Mailversand (M-Con) ist nicht Teil von AP-3 |

## Betrieb

```text
PPC_DATABASE_URL=… PPC_ADMIN_NETZE=10.0.10.0/24 ppc-admin dienst
PPC_DATABASE_URL=… ppc-admin bootstrap wolfgang "Wolfgang Preier"
```

| Variable | Vorgabe | Bedeutung |
|---|---|---|
| `PPC_ADMIN_ADRESSE` | `127.0.0.1:8095` | Adresse und Port |
| `PPC_ADMIN_RP_ID` | `admin.ppcshop.at` | WebAuthn-RP-ID |
| `PPC_ADMIN_ORIGINS` | `https://admin.ppcshop.at` | zulässige Origins (Komma); die Admin-App setzt diesen Origin in `clientDataJSON` |
| `PPC_ADMIN_NETZE` | `127.0.0.1/32,::1/128` | Büronetz in CIDR (Komma) |
| `PPC_ADMIN_CLIENTS` | – | JSON `{"clients":[{"id":"admin-mcp","geheimnis_hex":"…"}]}` |

## Tests

* Einheitentests: CBOR (RFC 8949 Anhang A, Ablehnungen, Zufallseingaben), base64url (RFC 4648), WebAuthn (Flags, rpIdHash, clientData, COSE, Zufallseingaben), Netze, Stufen.
* **ADM-01** (`tests/admin_db.rs`, in `ci/db-test.sh`): Erstzugang, Büronetz, Registrierung, Anmeldung, falsche Signatur, Wiederholung, fremder Schlüssel, geklonter Zähler, Maschine nur lesen, Stufe 2 mit IT-Ticket, Stufe 3 mit Einzelbestätigung und Freigabesitzung, Stufe 4 mit Anzeige, Bestätigung, 24 h Wartezeit und Ausführung, synchronisierter Passkey ohne Stufe 4, Abbrechen, Sperren beendet Sitzungen, Leerlauf, Sperre nach Fehlversuchen, Unveränderlichkeit, Rückbau verweigert, Rechte von `ppc_verify`. Ein Software-Authenticator (ES256, Ed25519) spielt Windows Hello und den FIDO2-Schlüssel.
* Rauchtest: `ppc-admin bootstrap` gegen die Wegwerf-Datenbank.

## OpenAPI

```yaml
openapi: 3.1.0
info:
  title: PPCShop Admin-API (Kern)
  version: "1"
  description: Nur aus dem Büronetz (O-30). Binärwerte base64url ohne Auffüllung.
servers:
  - url: https://admin.ppcshop.at
components:
  securitySchemes:
    sitzung: {type: http, scheme: bearer, description: Token aus /v1/anmeldung/abschluss}
    maschine: {type: apiKey, in: header, name: PPC-Client, description: "Protokoll v1 (PPC-ADMIN-v1): dazu PPC-Zeit, PPC-Nonce, PPC-Signatur; nur Stufe 1"}
  parameters:
    bestaetigung: {name: PPC-Bestaetigung, in: header, required: false, schema: {type: string, format: uuid}, description: Einzelbestätigung Stufe 3}
  schemas:
    Fehler: {type: object, properties: {fehler: {type: string}, error: {type: string}, hinweis: {type: string}, hint: {type: string}}}
    Aktion:
      type: object
      required: [grund]
      properties:
        grund: {type: string, minLength: 1, maxLength: 2000}
        it_ticket_id: {type: string, pattern: "^[A-Za-z0-9._-]{1,64}$"}
    Assertion:
      type: object
      required: [challenge_id, credential_id, client_data_json, authenticator_data, signatur]
      properties:
        challenge_id: {type: string, format: uuid}
        credential_id: {type: string}
        client_data_json: {type: string}
        authenticator_data: {type: string}
        signatur: {type: string}
    GetOptionen:
      type: object
      properties:
        challenge_id: {type: string, format: uuid}
        publicKey: {type: object, description: PublicKeyCredentialRequestOptions (JSON-Form)}
    Ergebnis: {type: object, properties: {event_id: {type: string, format: uuid}}}
  responses:
    Fehler: {description: Fehler, content: {application/json: {schema: {$ref: "#/components/schemas/Fehler"}}}}
paths:
  /v1/gesund:
    get: {summary: Version, security: [], responses: {"200": {description: ok}, "403": {$ref: "#/components/responses/Fehler"}}}
  /v1/anmeldung/start:
    post:
      summary: Challenge zur Anmeldung
      security: []
      requestBody: {content: {application/json: {schema: {type: object, required: [konto], properties: {konto: {type: string}}}}}}
      responses: {"200": {description: Optionen, content: {application/json: {schema: {$ref: "#/components/schemas/GetOptionen"}}}}, "429": {$ref: "#/components/responses/Fehler"}}
  /v1/anmeldung/abschluss:
    post:
      summary: Assertion prüfen, Sitzung anlegen
      security: []
      requestBody: {content: {application/json: {schema: {$ref: "#/components/schemas/Assertion"}}}}
      responses:
        "200": {description: "Sitzung: token, sitzung_id, konto, leerlauf_s, ablauf_absolut"}
        "401": {$ref: "#/components/responses/Fehler"}
  /v1/passkey/registrierung/start:
    post:
      summary: Optionen zur Registrierung (mit Einrichtungscode)
      security: []
      requestBody: {content: {application/json: {schema: {type: object, required: [einrichtungscode], properties: {einrichtungscode: {type: string}}}}}}
      responses: {"200": {description: "challenge_id, hardware_noetig, publicKey (PublicKeyCredentialCreationOptions)"}, "401": {$ref: "#/components/responses/Fehler"}}
  /v1/passkey/registrierung/abschluss:
    post:
      summary: Passkey speichern
      security: []
      requestBody:
        content:
          application/json:
            schema:
              type: object
              required: [challenge_id, client_data_json, attestation_object, bezeichnung]
              properties:
                challenge_id: {type: string, format: uuid}
                client_data_json: {type: string}
                attestation_object: {type: string}
                bezeichnung: {type: string, maxLength: 100}
      responses: {"201": {description: "credential_id, hardware, alg"}, "401": {$ref: "#/components/responses/Fehler"}}
  /v1/ich:
    get: {summary: Angemeldetes Konto, security: [{sitzung: []}, {maschine: []}], responses: {"200": {description: ok}, "401": {$ref: "#/components/responses/Fehler"}}}
  /v1/abmeldung:
    post: {summary: Sitzung beenden, security: [{sitzung: []}], responses: {"200": {description: ok}}}
  /v1/konten:
    get: {summary: Konten und Passkeys (Stufe 1), security: [{sitzung: []}, {maschine: []}], responses: {"200": {description: ok}}}
  /v1/offene-punkte:
    get: {summary: Offene Punkte mit IT-Ticket (Stufe 1), security: [{sitzung: []}, {maschine: []}], responses: {"200": {description: "punkte: nummer, typ, bezug, satz, prioritaet, frist, admin_stufe, status, bearbeiter, ticket, ticket_link"}}}
  /v1/vorgaenge:
    get: {summary: Offene Vorgänge (Stufe 1), security: [{sitzung: []}, {maschine: []}], responses: {"200": {description: ok}}}
    post:
      summary: Vorgang der Stufe 4 anlegen (Freigabesitzung nötig)
      security: [{sitzung: []}]
      requestBody:
        content:
          application/json:
            schema:
              allOf:
                - $ref: "#/components/schemas/Aktion"
                - type: object
                  required: [aktion, inhalt]
                  properties:
                    aktion: {type: string, enum: [admin.konto_anlegen, admin.passkey_hinzufuegen, admin.konto_entsperren, admin.stufe_aendern]}
                    inhalt: {type: object, description: "konto; dazu name und hoechste_stufe (anlegen), hardware (passkey), hoechste_stufe (stufe_aendern)"}
      responses: {"201": {description: "id, inhalt_sha256, anzeige (Link fürs zweite Gerät), bestaetigen_bis"}, "403": {$ref: "#/components/responses/Fehler"}}
  /v1/vorgang/{id}/anzeige:
    get:
      summary: Vorgang am zweiten Gerät anzeigen, Challenge holen
      security: []
      parameters: [{name: id, in: path, required: true, schema: {type: string, format: uuid}}, {name: k, in: query, required: true, schema: {type: string}}]
      responses: {"200": {description: "vorgang, inhalt_sha256, challenge_id, publicKey, hinweis"}, "404": {$ref: "#/components/responses/Fehler"}, "409": {$ref: "#/components/responses/Fehler"}, "410": {$ref: "#/components/responses/Fehler"}}
  /v1/vorgang/{id}/bestaetigen:
    post:
      summary: Vorgang mit Hardware-Schlüssel bestätigen; Ausführung frühestens 24 h später
      security: []
      parameters: [{name: id, in: path, required: true, schema: {type: string, format: uuid}}]
      requestBody: {content: {application/json: {schema: {allOf: [{$ref: "#/components/schemas/Assertion"}, {type: object, required: [k], properties: {k: {type: string}}}]}}}}
      responses: {"200": {description: "status, ausfuehrbar_ab, bestaetigt_von"}, "401": {$ref: "#/components/responses/Fehler"}}
  /v1/vorgaenge/{id}/ausfuehren:
    post:
      summary: Bestätigten Vorgang ausführen (Stufe 4, Freigabesitzung)
      security: [{sitzung: []}]
      parameters: [{name: id, in: path, required: true, schema: {type: string, format: uuid}}]
      responses: {"200": {description: "Ergebnis der Aktion (z. B. einrichtungscode) und event_id"}, "409": {$ref: "#/components/responses/Fehler"}, "410": {$ref: "#/components/responses/Fehler"}}
  /v1/vorgaenge/{id}/abbrechen:
    post:
      summary: Vorgang abbrechen (Stufe 2)
      security: [{sitzung: []}]
      parameters: [{name: id, in: path, required: true, schema: {type: string, format: uuid}}]
      requestBody: {content: {application/json: {schema: {$ref: "#/components/schemas/Aktion"}}}}
      responses: {"200": {description: ok, content: {application/json: {schema: {$ref: "#/components/schemas/Ergebnis"}}}}}
  /v1/bestaetigung/start:
    post:
      summary: Challenge für Freigabesitzung oder Einzelbestätigung (Stufe 3)
      security: [{sitzung: []}]
      requestBody:
        content:
          application/json:
            schema:
              type: object
              required: [art]
              properties:
                art: {type: string, enum: [freigabesitzung, aktion]}
                pfad: {type: string, description: "bei aktion: Pfad der späteren Anfrage"}
                koerper: {type: object, description: "bei aktion: Körper der späteren Anfrage"}
      responses: {"200": {description: Optionen, content: {application/json: {schema: {$ref: "#/components/schemas/GetOptionen"}}}}}
  /v1/bestaetigung/abschluss:
    post:
      summary: Assertion prüfen
      security: [{sitzung: []}]
      requestBody: {content: {application/json: {schema: {$ref: "#/components/schemas/Assertion"}}}}
      responses: {"200": {description: "freigabe_bis bzw. bestaetigung_id und gueltig_bis"}, "401": {$ref: "#/components/responses/Fehler"}}
  /v1/konten/{id}/name:
    post:
      summary: Anzeigenamen ändern (Stufe 2)
      security: [{sitzung: []}]
      parameters: [{name: id, in: path, required: true, schema: {type: string}}]
      requestBody: {content: {application/json: {schema: {allOf: [{$ref: "#/components/schemas/Aktion"}, {type: object, required: [name], properties: {name: {type: string}}}]}}}}
      responses: {"200": {description: ok, content: {application/json: {schema: {$ref: "#/components/schemas/Ergebnis"}}}}}
  /v1/konten/{id}/sperren:
    post:
      summary: Konto sperren, Sitzungen und offene Vorgänge beenden (Stufe 3)
      security: [{sitzung: []}]
      parameters: [{name: id, in: path, required: true, schema: {type: string}}, {$ref: "#/components/parameters/bestaetigung"}]
      requestBody: {content: {application/json: {schema: {$ref: "#/components/schemas/Aktion"}}}}
      responses: {"200": {description: ok}, "403": {$ref: "#/components/responses/Fehler"}}
  /v1/passkeys/{credential_id}/widerrufen:
    post:
      summary: Passkey widerrufen, seine Sitzungen beenden (Stufe 3)
      security: [{sitzung: []}]
      parameters: [{name: credential_id, in: path, required: true, schema: {type: string}}, {$ref: "#/components/parameters/bestaetigung"}]
      requestBody: {content: {application/json: {schema: {$ref: "#/components/schemas/Aktion"}}}}
      responses: {"200": {description: ok}, "403": {$ref: "#/components/responses/Fehler"}}
```

Co-author OpenAI Codex. Seit 0.8.23 ordnet ShopLab Artikel nach Hersteller, Lieferant, Herstellerartikelnummer und optionaler Charge eindeutig zu. Gruppen vererben öffentliche Merkmale über den Hauptpfad und unterstützen automatische Zuordnungen. Die Admin-Anmeldung bietet optional ein Cookie für den eigenen PC mit zwei Stunden Leerlauf und zwölf Stunden Höchstdauer.
