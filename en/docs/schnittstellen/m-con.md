> English machine translation for review · Co-author OpenAI Codex · [German source](../../../docs/schnittstellen/m-con.md)

# IF-11 · Transfer of PPCShop to M-Con

Co-author: OpenAI Codex · 16.12.2026 · AP-12, before phase 1 · Contract for implementation, not yet a shipping client

The opposite side is determined by [M-Con 0.2.8](https://github.com/WPreier/M-Con/blob/66e6e14/docs/API.md) and the [client configuration]](https://github.com/WPreier/M-Con/blob/66e6e14/internal/config/config.go). Base address, feedback URL, allowed sender, time window and key identifier in the respective environment. M-Con admin access is not required for PPCShop.

## Shipping and status

1. AP-11 creates a task per message, recipient and revision in the commit of the partition process. Check templates for BEL-03–05, R-35 and the second address separately at A-ADM-07. Do not trigger automatic customer mail at paper exception. No account details or access tokens are included in the journal.
2. After commit over TLS `POST /v1/messages` The JSON with `from` from allowed_from, `to` as a list of recipients, `subject`, `text`, optional `html` and `attachments`. Per Annex `filename`, `content_type`, `content_base64`. Check the document file and the released version of the legal texts on the basis of their hashes before dispatch.
3. The default values of the client are 20 receivers, 10 attachments and 10 MiB for max_message_bytes. The configured limit values and the limit of the input are effective. Check the size of the actually encoded request including Base64 and the generated mail. Run borderline cases below, above and above the limit against the test instance. Inadmissible size creates a task, never leave attachments silent.
4. Signature according to HMAC v2 with mandatory header `X-MCon-Signature-Version: 2` and `X-MCon-Key`, `X-MCon-Timestamp`, `X-MCon-Nonce` and `X-MCon-Signature`. For POST, a stable `Idempotency-Key` use per dispatch order. When repeated identical useful bytes and same key, new nonce and new signature. No new revision with overtime.
5. Read the state at 202. `received` means handover, `blocked` requires clarification. 200 in repetition and `deduped` 409 means contradictory content, blocking further attempts. Save ID and content_sha256 of the generated RFC822 message. The latter differs from the hash of the JSON request. For known ID `GET /v1/messages/{id}` Sign with the same client. Repeat the same without ID only within the confirmed idempotency period, otherwise manually synchronize.
6. If the feedback is unclear, the shop does not take over a second SMTP delivery. M-Con is responsible for the transport. `POST /v1/messages/{id}/cancel` use only before final acceptance by the shipping process and retrieve the actual final state.

## Feedback

Proposed internal receiver in PPCShop is `POST /intern/m-con/ereignisse`. Set URL on both sides before integration. Check Webhook v2 according to the above API with client, event, event ID, time, endpoint and bodyhash. Accept only expected clients and fresh, validly signed events. Uniqueness about client and event ID. Only after permanent entrance positive acknowledge. If you fail, check status.

| Event | Effect |
|---|---|
| Accepted | Log handover, no delivery claim |
| s | MAIL_ANNOMMMEN with Mailhash, no statement about the inbox |
| blocked, dead | Task with reason, check alternative contact, monitor deadlines independently |
| Cancelled | Document abort, no automatic re-assignment |

A later bounce is not a documented event of this API. Until a separate return channel is agreed, assign backrunners in the monitored mailbox to a process and treat as a task. MAIL_ZUGESTELLT only with independent delivery certificate. A late accepted must not reset sent.

## Automatic acceptance

IF-11 and MAIL-01 against real isolated M-Con instance with mailpit as downstream SMTP target. Check that a connection termination after acceptance with the same repetition creates exactly one message. Compare attachments and raw mail from the test environment. Indulge in delivery, double and delayed events, test blocked address and status call separately. Only synthetic receivers. Decrease productive accessibility, confidence check of the TLS connection and return processing separately before activation.
