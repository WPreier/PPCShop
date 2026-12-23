> English machine translation for review · Co-author OpenAI Codex · [German source](../../docs/admin-api.md)

# Admin API (`ppc-admin`)

## Browser session · 0.8.18 · Co-author OpenAI Codex

The browser uses X-PPC-Admin: 1 and a host-only session cookie (__Host-ppc-admin, Secure, HttpOnly, SameSite=Strict, Path=/). It receives no bearer token in JSON. Reload validates the current session via GET /api/v1/ich and restores the selected section. Unsaved fields are not restored. Default idle timeout 30 minutes, maximum 12 hours. Sign out on shared devices. The API still supports separate clients using bearer tokens.

## Decision of 20.12.2026 · Co-author OpenAI Codex

Administrators manage access interactively on the server, locally or through an SSH terminal. An authorized switch to the service account is required. The browser may bind a passkey only with a single-use code issued by the console. Three consecutive failed sign-ins trigger a ten-minute lock. The tenth lock requires manual intervention and queues an email and a helpdesk ticket. See the [operator guide](https://github.com/WPreier/PPCShop/blob/main/en/docs/console.md). Previous web approvals for accounts and passkeys are historical. Other business approvals remain separate.

As of 11.12.2026, Work Package AP-3 (module week 5, part a). ShopPlan, chapter 13 (Security, Admin-MCP), chapter 14, chapter 41, section 4 (four admin levels, O-82), chapter 48 §2.3 (IT ticket per admin action), O-30 (office network only).

`ppc-admin` It's a private service. The admin app (WPF) and later the admin MCP only talk to him. This level includes the following: **Core**: Registration with passkey, meetings, step check, step 4 operations and administration of admin accesses themselves. The technical endpoints (catalogue, prices, sellers, customers, orders, read journal) follow in AP-6 and use the same test.

## Structure

| Part | File | Contents |
|---|---|---|
| WebAuthn | `src/webauthn.rs`, `src/cbor.rs`, `src/b64.rs` | Examination of registration (§7.1) and registration (§7.2) according to W3C WebAuthn Level 3 on AWS-LC; strict CBOR readers |
| Steps | `src/stufe.rs` | four stages, all deadlines as constants |
| Office network | `src/netz.rs` | Networks in CIDR, verification of TCP sender address |
| Service | `src/dienst.rs` | Endpoints, one database transaction per request |
| Programme | `src/main.rs` | `ppc-admin dienst`, `ppc-admin einrichten <konto> <name>` |
| Database | `migrationen/0010_admin_zugang.sql` | Scheme `admin` |

## The four stages

| Stage | Examples | What the Service Asks | Journal |
|---|---|---|---|
| 1 Read | `GET /v1/ich`, `/v1/konten`, `/v1/vorgaenge` | Passkey session, idle 30 min (ShopLab opt-in 120 min), maximum 12 h; or machine with log v1 | – |
| 2 Amend | Display name, Cancel process | 2nd meeting | ADMIN_ACTION, confirmation `keine` |
| 3 Critical | Lock account, revoke passkey | **Individual confirmation** with passkey for this exact request (head `PPC-Bestaetigung`) **or** open **Release session** (≤ 15 min) | ADMIN_AKTION, `passkey` ==References== `freigabesitzung` |
| 4 Maximum | new account, further passkey, unlock, change level | Create process in the sharing session → Confirmation on **second device** with **Hardware Keys** a Level 4 account → execution at the earliest **24 h** After that, again in a release session | ADMIN_AKTION, `transaktionsbestaetigung` |

Each account has a **highest level** (1 to 4). An action over this level is rejected by 403. This allows later roles (administrative, delivery, accounting only read, technology; chapter 13 point 5) to be represented.

Each writing action requires a **Reason** (1 to 2000 characters) and takes a **IT Ticket ID** an (`it_ticket_id`, Kap. 48 §2.3). Both are in the `journal.admin_aktion`.

### Stage 4 in progress

1. Admin PC: `POST /v1/bestaetigung/start` with `{"art":"freigabesitzung"}`"Passkey, `…/abschluss` → Release 15 min.
2. Admin PC: `POST /v1/vorgaenge` with action, content, reason, IT ticket. The server sets the process **Unchangeable** fixed (canonical JSON, SHA-256) and returns an ad link (incidentally, only its hash is saved). The internal web interface shows the link to transfer to the second device. A QR code is planned (co-author OpenAI Codex).
3. Second device (mobile browser): `GET /v1/vorgang/{id}/anzeige?k=…` shows action and content **as the server has saved it**, and delivers a challenge derived from identifier, process, content hash and coincidence. Only hardware keys of Level 4 accounts are allowed.
4. Second device: `POST /v1/vorgang/{id}/bestaetigen` with the assertion. The process is: `bestaetigt`, executable from now + 24 h; a message to the second address is created (`admin.mitteilung`; Shipping with M-Con will be later).
5. After 24 hours, admin PC in a new release session: `POST /v1/vorgaenge/{id}/ausfuehren`. The content is re-examined and executed. Until then, any admin can use the process `…/abbrechen` Stop. Locking an account cancels its open operations.

Deadlines: confirm within 1 h, then executable for 7 days.

### First access

Without passkey, there is no transaction confirmation. That's why `ppc-admin einrichten <konto> <name>` **on the server** the first level 4 account and issue a configuration code (24 h, once). It's only possible if **none** Account has a valid passkey. The ADMIN_ACTION is booked `admin.einrichten` with level 4 and confirmation `server_konsole`. Migration 0010 allows this value **only** for this action.

With the code, the admin app registers the passkey: `POST /v1/passkey/registrierung/start` → `navigator.credentials.create` ==References== `WebAuthNAuthenticatorMakeCredential` → `…/abschluss`. Event `ADMIN_PASSKEY_REGISTRIERT` (only information, pseudonym of the key).

Further passkeys and accounts are only created through Level 4 operations (`admin.passkey_hinzufuegen`, `admin.konto_anlegen`). The execution of these provides a new setup code.

## Security in service

* **Office network only** (O-30): Requests from addresses outside of the `PPC_ADMIN_NETZE` get 403, too `/v1/gesund`. The TCP sender address is decisive, never `X-Forwarded-For`.
* **Passkeys:** UP and UV mandatory; RP ID hash, Origin, type, challenge, `crossOrigin` tested; procedure ES256, EdDSA, RS256 (2048 to 4096 bit). Counter that does not rise is rejected (cloning key). Each challenge is 5 min and **once**"A mistry also consumes it.
* **Mistry:** 5 rejected logins of an account in 15 min lock further attempts for the rest of the window (429). All tests are carried out in: `admin.anmeldung` (immutable). The client only experiences "login refused", the reason only the protocol. Unknown accounts get the same answer as known accounts.
* **Meetings:** Token 32 bytes of chance, only its SHA-256 is in the database. Lock, cancel the passkey, idle and maximum duration finish the session; the reason is saved.
* **Individual confirmation (level 3):** The challenge is at SHA-256 about the canonical JSON `{"pfad":…, "koerper":…}` The A confirmation for another request, a second time or after 5 min does not apply.
* **Machines (Protocol v1):** Heads and signing line like SD-01 (`docs/schnittstellen/signierdienst.md`), protocol identifier `PPC-ADMIN-v1`, Time window 120 s, Nonce once. Machinery may: **only level 1** (Ch. 13: Changing tools of the admin MCP never without passkey).
* **Rights:** The service is reported as `ppc_core` an. `ppc_verify` reads accounts, keys (public), transactions and log, but no session and setup hashes. Accounts, passkeys and operations will never be deleted.
* **Answers:** `Cache-Control: no-store`, `X-Content-Type-Options: nosniff`; Requests over 64 KiB → 413.

## Designs (confirmed)

Wolfgang Preier confirmed all seven interpretations on 16.12.2026 at 00:52.

| Nr. | Interpretation | Why |
|---|---|---|
| A-ADM-01 | First access via the server console with confirmation `server_konsole`, only as long as no valid passkey exists | Without passkey level 4 is not possible; whoever comes to the console has full access anyway |
| A-ADM-02 | Own WebAuthn check on AWS-LC instead `webauthn-rs` (as confirmed by Wolfgang on 11.12.2026). Attestation is read, but **not checked against FIDO MDS3**; "Hardware key" = Flag BE = 0 | `webauthn-rs` is MPL-2.0 (not in `deny.toml`) and brings about 200 Crates. A misreported BE is limited because each new key needs level 4. MDS3 test as a step later |
| A-ADM-03 | Deadlines: Meeting maximum 12 h, Challenge 5 min, individual confirmation 5 min, confirm process within 1 h, then executable 7 days, setup code 24 h, lock after 5 attempts to fail in 15 min | Chapter 41 only mentions 30 min idle, 15 min release and 24 h waiting time |
| A-ADM-04 | Lock account and withdraw passkey **Stage 3** (immediately), unlock is **Stage 4** | Locking must be quick when lost; unlocking opens again an access like a new |
| A-ADM-05 | Confirm any Level 4 account with hardware key, including the creation of the | At present, only one person is present; "second person" (Ch. 13: 4) comes with several admins |
| A-ADM-06 | TLS 1.3 with X25519MLKEM768 before `ppc-admin` is not yet built: the service listens to the HTTP `127.0.0.1:8095` (default) | As with the signing service open (week 2 rest); before level 0 necessary |
| A-ADM-07 | Mail to the second address at level 4 is only used as `admin.mitteilung` created | Mail delivery (M-Con) is not part of AP-3 |

## Operation

```text
PPC_DATABASE_URL=… PPC_ADMIN_NETZE=10.0.10.0/24 ppc-admin dienst
PPC_DATABASE_URL=… ppc-admin einrichten wolfgang "Wolfgang Preier"
```

| Variable | Default | Meaning |
|---|---|---|
| `PPC_ADMIN_ADRESSE` | `127.0.0.1:8095` | Address and port |
| `PPC_ADMIN_RP_ID` | `admin.ppcshop.at` | WebAutn-RP-ID |
| `PPC_ADMIN_ORIGINS` | `https://admin.ppcshop.at` | allowed Origins (comma); the Admin app sets this Origin in `clientDataJSON` |
| `PPC_ADMIN_NETZE` | `127.0.0.1/32,::1/128` | Office network in CIDR (Comma) |
| `PPC_ADMIN_CLIENTS` | – | JSON `{"clients":[{"id":"admin-mcp","geheimnis_hex":"…"}]}` |

## Tests

* Unit tests: CBOR (RFC 8949 Appendix A, rejections, random inputs), base64url (RFC 4648), WebAuthn (flags, rpIdHash, clientData, COSE, random inputs), networks, stages.
* **ADM-01** (`tests/admin_db.rs`, in `ci/db-test.sh`): First access, office network, registration, registration, false signature, repetition, foreign key, cloned counter, machine read only, level 2 with IT ticket, level 3 with single confirmation and clearance session, level 4 with display, confirmation, 24 h waiting time and execution, synchronized passkey without level 4, cancel, lock ended sessions, idle, lock after wrong attempts, immutability, denied dismantling, rights of `ppc_verify`. A software authenticator (ES256, Ed25519) plays Windows Hello and the FIDO2 key.
* Smoke test: `ppc-admin einrichten` against the throw-away database.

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

Co-author OpenAI Codex. ShopLab 0.8.23 uniquely identifies SKUs by manufacturer, supplier, manufacturer part number and optional batch. Groups inherit public attributes via the primary path and support rule-based memberships. Administrators may opt into a private-PC cookie with two hours of idle time and a twelve-hour hard limit.
