> English version · [German source](../../docs/admin-api.md) · The OpenAPI block below is a contract and stays in German.

# Admin API (`ppc-admin`)

## Browser session · 0.8.18 · Co-author OpenAI Codex

The browser uses X-PPC-Admin: 1 and a host-only session cookie (__Host-ppc-admin, Secure, HttpOnly, SameSite=Strict, Path=/). It receives no bearer token in JSON. Reload validates the current session via GET /api/v1/ich and restores the selected section. Unsaved fields are not restored. Default idle timeout 30 minutes, maximum 12 hours. Sign out on shared devices. The API still supports separate clients using bearer tokens.

## Decision of 20.12.2026 · Co-author OpenAI Codex

Administrators manage access interactively on the server, locally or through an SSH terminal. An authorized switch to the service account is required. The browser may bind a passkey only with a single-use code issued by the console. Three consecutive failed sign-ins trigger a ten-minute lock. The tenth lock requires manual intervention and queues an email and a helpdesk ticket. See the [operator guide](https://github.com/WPreier/PPCShop/blob/main/en/docs/console.md). Previous web approvals for accounts and passkeys are historical. Other business approvals remain separate.

As of 11.12.2026, work package AP-3 (module week 5, part a). ShopPlan ch. 13 (security, admin MCP), ch. 14, ch. 41 section 4 (four admin levels, O-82), ch. 48 §2.3 (IT ticket per admin action), O-30 (office network only).

`ppc-admin` is a separate service. The admin app (WPF) and later the admin MCP talk only to it. This version contains the **core**: sign-in with a passkey, sessions, level checks, level 4 operations and the management of the admin accounts themselves. The business endpoints (catalogue, prices, warehouses, customers, orders, reading the journal) follow in AP-6 and use the same checks.

## Structure

| Part | File | Contents |
|---|---|---|
| WebAuthn | `src/webauthn.rs`, `src/cbor.rs`, `src/b64.rs` | Verification of registration (§7.1) and sign-in (§7.2) according to W3C WebAuthn Level 3 on AWS-LC; strict CBOR reader |
| Levels | `src/stufe.rs` | four levels, all time limits as constants |
| Office network | `src/netz.rs` | Networks in CIDR, check of the TCP source address |
| Service | `src/dienst.rs` | Endpoints, one database transaction per request |
| Program | `src/main.rs` | `ppc-admin dienst`, `ppc-admin bootstrap <konto> <name>` |
| Database | `migrationen/0010_admin_zugang.sql` | Schema `admin` |

## The four levels

| Level | Examples | What the service requires | Journal |
|---|---|---|---|
| 1 Read | `GET /v1/ich`, `/v1/konten`, `/v1/vorgaenge`, `/v1/offene-punkte` | Session (passkey), idle limit 30 min (ShopLab optionally 120 min), at most 12 h; or a machine with protocol v1 | – |
| 2 Change | Display name, cancel an operation | Session | ADMIN_AKTION, confirmation `keine` |
| 3 Critical | Lock an account, revoke a passkey | **Individual confirmation** with a passkey for exactly this request (header `PPC-Bestaetigung`) **or** an open **approval session** (≤ 15 min) | ADMIN_AKTION, `passkey` or `freigabesitzung` |
| 4 Highest | new account, further passkey, unlock, change level | Create the operation in an approval session → confirm on a **second device** with a **hardware key** of a level 4 account → execute **24 h** later at the earliest, again in an approval session | ADMIN_AKTION, `transaktionsbestaetigung` |

Every account has a **highest level** (1 to 4). An action above this level is rejected with 403. This makes later roles possible (administration, delivery, read-only accounting, technical staff; ch. 13 item 5).

Every writing action requires a **reason** (1 to 2000 characters) and accepts an **IT ticket ID** (`it_ticket_id`, ch. 48 §2.3). Both are stored in `journal.admin_aktion`.

### Level 4 step by step

1. Admin PC: `POST /v1/bestaetigung/start` with `{"art":"freigabesitzung"}`, passkey, `…/abschluss` → approval for 15 min.
2. Admin PC: `POST /v1/vorgaenge` with action, content, reason and IT ticket. The server fixes the operation so that it **cannot be changed** (canonical JSON, SHA-256) and returns a display link (random, only its hash is stored). The internal web interface shows the link so that it can be transferred to the second device. A QR code is planned (co-author OpenAI Codex).
3. Second device (phone browser): `GET /v1/vorgang/{id}/anzeige?k=…` shows the action and its content **as the server stored them** and returns a challenge derived from an identifier, the operation, the content hash and random data. Only hardware keys of level 4 accounts are allowed.
4. Second device: `POST /v1/vorgang/{id}/bestaetigen` with the assertion. The operation is now `bestaetigt` and can be executed 24 h later; a notification to the second address is created (`admin.mitteilung`; sending with M-Con comes later).
5. After 24 h, on the admin PC in a new approval session: `POST /v1/vorgaenge/{id}/ausfuehren`. The content is checked again and executed. Until then any admin can stop the operation with `…/abbrechen`. Locking an account cancels its open operations.

Time limits: confirm within 1 h, then executable for 7 days.

### First access

Without a passkey there is no transaction confirmation. `ppc-admin bootstrap <konto> <name>` therefore creates the first account with level 4 **on the server** and prints an enrolment code (24 h, single use). This works only as long as **no** account has a valid passkey. It is recorded as ADMIN_AKTION `admin.einrichten` with level 4 and confirmation `server_konsole`. Migration 0010 allows this value **only** for this action.

With the code, the admin app registers the passkey: `POST /v1/passkey/registrierung/start` → `navigator.credentials.create` or `WebAuthNAuthenticatorMakeCredential` → `…/abschluss`. Event `ADMIN_PASSKEY_REGISTRIERT` (information only, pseudonym of the key).

Further passkeys and accounts are created only through level 4 operations (`admin.passkey_hinzufuegen`, `admin.konto_anlegen`). Executing them returns a new enrolment code.

## Security in the service

* **Office network only** (O-30): requests from addresses outside `PPC_ADMIN_NETZE` get 403, including `/v1/gesund`. The TCP source address counts, never `X-Forwarded-For`.
* **Passkeys:** UP and UV are mandatory; RP ID hash, origin, type, challenge and `crossOrigin` are checked; algorithms ES256, EdDSA, RS256 (2048 to 4096 bits). A counter that does not increase is rejected (cloned key). Each challenge is valid for 5 min and **once**; a failed attempt uses it up as well.
* **Failed attempts:** 5 rejected sign-ins of an account within 15 min block further attempts for the rest of the window (429). All attempts are in `admin.anmeldung` (immutable). The client only learns "Anmeldung abgelehnt" (sign-in rejected), the reason is only in the log. Unknown accounts get the same answer as known ones.
* **Sessions:** the token is 32 bytes of random data, only its SHA-256 is in the database. Locking, revoking the passkey, the idle limit and the maximum duration end the session; the reason stays stored.
* **Individual confirmation (level 3):** the challenge is bound to the SHA-256 of the canonical JSON `{"pfad":…, "koerper":…}`. A confirmation is not valid for another request, a second time or after 5 min.
* **Machines (protocol v1):** headers and signing line as in SD-01 (`docs/schnittstellen/signierdienst.md`), protocol identifier `PPC-ADMIN-v1`, time window 120 s, nonce once. Machines are allowed **level 1 only** (ch. 13: tools of the admin MCP that change data never run without a passkey).
* **Permissions:** the service connects as `ppc_core`. `ppc_verify` reads accounts, (public) keys, operations and the sign-in log, but no session or enrolment hashes. Accounts, passkeys and operations are never deleted.
* **Responses:** `Cache-Control: no-store`, `X-Content-Type-Options: nosniff`; requests over 64 KiB → 413.

## Interpretations (confirmed)

Wolfgang Preier confirmed all seven interpretations on 16.12.2026 at 00:52.

| No. | Interpretation | Why |
|---|---|---|
| A-ADM-01 | First access through the server console with confirmation `server_konsole`, only as long as no valid passkey exists | Level 4 cannot be met without a passkey; anyone who can reach the console has full access anyway |
| A-ADM-02 | Own WebAuthn verification on AWS-LC instead of `webauthn-rs` (confirmed by Wolfgang on 11.12.2026). The attestation is read but **not checked against FIDO MDS3**; "hardware key" = flag BE = 0 | `webauthn-rs` is MPL-2.0 (not in `deny.toml`) and brings about 200 crates. A falsely reported BE has limited effect, because every new key itself needs level 4. The MDS3 check follows later as a separate step |
| A-ADM-03 | Time limits: session at most 12 h, challenge 5 min, individual confirmation 5 min, confirm an operation within 1 h, then executable for 7 days, enrolment code 24 h, block after 5 failed attempts in 15 min | Ch. 41 names only 30 min idle, 15 min approval and a 24 h waiting period |
| A-ADM-04 | Locking an account and revoking a passkey are **level 3** (immediate), unlocking is **level 4** | Locking must be quick after a loss; unlocking opens an access again, just like creating a new one |
| A-ADM-05 | Every level 4 account with a hardware key may confirm, including the one that created the operation | At present there is only one person; the "second person" (ch. 13 item 4) comes with several admins |
| A-ADM-06 | TLS 1.3 with X25519MLKEM768 in front of `ppc-admin` has not been built yet: the service listens over HTTP on `127.0.0.1:8095` (default) | Open, as with the signing service (rest of week 2); needed before stage 0 |
| A-ADM-07 | The mail to the second address for level 4 is only created as `admin.mitteilung` | Mail delivery (M-Con) is not part of AP-3 |

## Operation

```text
PPC_DATABASE_URL=… PPC_ADMIN_NETZE=10.0.10.0/24 ppc-admin dienst
PPC_DATABASE_URL=… ppc-admin bootstrap wolfgang "Wolfgang Preier"
```

| Variable | Default | Meaning |
|---|---|---|
| `PPC_ADMIN_ADRESSE` | `127.0.0.1:8095` | Address and port |
| `PPC_ADMIN_RP_ID` | `admin.ppcshop.at` | WebAuthn RP ID |
| `PPC_ADMIN_ORIGINS` | `https://admin.ppcshop.at` | permitted origins (comma); the admin app sets this origin in `clientDataJSON` |
| `PPC_ADMIN_NETZE` | `127.0.0.1/32,::1/128` | Office network in CIDR (comma) |
| `PPC_ADMIN_CLIENTS` | – | JSON `{"clients":[{"id":"admin-mcp","geheimnis_hex":"…"}]}` |

## Tests

* Unit tests: CBOR (RFC 8949 appendix A, rejections, random input), base64url (RFC 4648), WebAuthn (flags, rpIdHash, clientData, COSE, random input), networks, levels.
* **ADM-01** (`tests/admin_db.rs`, in `ci/db-test.sh`): first access, office network, registration, sign-in, wrong signature, replay, foreign key, cloned counter, read-only machine, level 2 with IT ticket, level 3 with individual confirmation and approval session, level 4 with display, confirmation, 24 h waiting period and execution, synchronised passkey without level 4, cancelling, locking ends sessions, idle limit, block after failed attempts, immutability, reverse migration refused, permissions of `ppc_verify`. A software authenticator (ES256, Ed25519) plays Windows Hello and the FIDO2 key.
* Smoke test: `ppc-admin bootstrap` against the disposable database.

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
    get: {summary: Open items with IT ticket (level 1), security: [{sitzung: []}, {maschine: []}], responses: {"200": {description: "punkte: nummer, typ, bezug, satz, prioritaet, frist, admin_stufe, status, bearbeiter, ticket, ticket_link"}}}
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

Co-author OpenAI Codex. Since 0.8.23 ShopLab uniquely identifies SKUs by manufacturer, supplier, manufacturer part number and optional batch. Groups inherit public attributes via the primary path and support rule-based memberships. Administrators may opt into a private-PC cookie with two hours of idle time and a twelve-hour hard limit.
