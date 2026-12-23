> English version · [German source](../../../docs/schnittstellen/m-con.md)

# IF-11 · Handover from PPCShop to M-Con

Co-author: OpenAI Codex · 21.12.2026 · [AP-12 mail test](../ap12.md) · Production connection open

For the other side, [M-Con 0.2.8](https://github.com/WPreier/M-Con/blob/66e6e14/docs/API.md) and the [client configuration](https://github.com/WPreier/M-Con/blob/66e6e14/internal/config/config.go) are authoritative. Set the base address, feedback URL, permitted senders, time window and key identifier in each environment. PPCShop does not need admin access to M-Con.

## Sending and status

1. In the commit of the business operation, AP-11 creates one job per message, recipient and revision. Check the templates for BEL-03–05, R-35 and the second address in A-ADM-07 separately. With the paper exception, do not trigger an automatic customer mail. Do not copy account data or access tokens into the journal.
2. After the commit, call `POST /v1/messages` over TLS. JSON with `from` from allowed_from, `to` as a list with one recipient, `subject`, `text`, optionally `html` and `attachments`. Per attachment `filename`, `content_type`, `content_base64`. Before sending, check the document file and the approved version of the legal texts by their hashes.
3. The default values of the client are 20 recipients, 10 attachments and 10 MiB for max_message_bytes. The configured limits and the limit of the entry point are what apply. Check the size of the actually encoded request including Base64 and of the generated mail. Run borderline cases below, at and above the limit against the test instance. A size that is not permitted creates a task; never leave out attachments silently.
4. Signature according to HMAC v2 with the mandatory header `X-MCon-Signature-Version: 2` and `X-MCon-Key`, `X-MCon-Timestamp`, `X-MCon-Nonce` and `X-MCon-Signature`. For POST use a stable `Idempotency-Key` per sending job. On repetition use identical payload bytes and the same key, a new nonce and a new signature. No new revision for a mere timeout.
5. On 202 read the state. `received` means handed over, `blocked` needs clarification. Assign 200 on repetition and `deduped` to the original message. 409 means contradicting content; block further attempts. Store the ID and content_sha256 of the generated RFC822 message. The latter differs from the hash of the JSON request. If the ID is known, sign `GET /v1/messages/{id}` with the same client. Without an ID, repeat identically only within the confirmed idempotency period, otherwise reconcile manually.
6. If the feedback is unclear, the shop does not make a second SMTP delivery. M-Con is responsible for the transport. Use `POST /v1/messages/{id}/cancel` only before the sending process has finally taken over, and fetch the actual final state.

## Feedback

The proposed internal receiver in PPCShop is `POST /intern/m-con/ereignisse`. Both sides must agree on the URL before integration. Check webhook v2 according to the API above with client, event, event ID, time, endpoint and body hash. Accept only expected clients and fresh, validly signed events. Uniqueness through client and event ID. Acknowledge positively only after durable receipt. After an outage, catch up with a status query.

| Event | Effect |
|---|---|
| accepted | Log the handover, no claim of delivery |
| sent | MAIL_ANGENOMMEN with mail hash, no statement about the inbox |
| blocked, dead | Task with a reason, check an alternative contact, monitor deadlines independently |
| cancelled | Document the cancellation, no automatic redelivery |

A later bounce is not a documented event of this API. Until a separate return channel has been agreed, assign returned mails in the monitored mailbox to a case and treat them as a task. MAIL_ZUGESTELLT only with independent proof of delivery. A late accepted must not reset sent.

## Automatic acceptance

IF-11 and MAIL-01 against a real isolated M-Con instance with Mailpit as the downstream SMTP target. Check that a connection loss after acceptance, followed by an identical repetition, creates exactly one message. Compare attachments and raw mail from the test environment. Test undeliverable mail, duplicate and late events, a blocked address and the status query separately. Synthetic recipients only. Accept production reachability, trust verification of the TLS connection and handling of returned mail separately before release.
