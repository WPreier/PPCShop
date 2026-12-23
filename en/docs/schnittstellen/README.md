> English version · [German source](../../../docs/schnittstellen/README.md)

# Interfaces to the seal services

As of 9.12.2026, PPCShop 0.3.0. These three interfaces are **contracts from the point of view of PPCShop**. For now the other side is a simulator in ShopTest that **provisionally accepts** the contract and implements it in the same way. A real provider must fulfil the contract, or the adapter has to be changed (new version of this document).

| No. | Interface | Real other side | Provisional other side | ShopPlan |
|---|---|---|---|---|
| SD-01 | [Signing service protocol v1](signierdienst.md) | `ppc-signer dienst` on the signing VM | `signier-sim` (ShopTest) | Ch. 06, O-32 |
| SD-02 | [Timestamp RFC 3161](zeitstempel.md) | qualified trust service provider (eIDAS) | `tsa-sim` (ShopTest) | Ch. 06, O-21, V-39 |
| SD-03 | [WORM storage S3 Object Lock](worm.md) | object storage with Object Lock COMPLIANCE | `worm-sim` (ShopTest) | Ch. 40, O-09, V-08 |
| SD-04 to SD-09 | [CRADiPa: product data, packing station/EPR, reports, passport, seal, MCP](cradipa.md) | `cradipa-edge` (CRADiPa, open source) | none: real CRADiPa at a fixed commit (`ci/cradipa-test.sh`) | Ch. 50, O-104 to O-106 |

Both sides are tested by `ci/sim-test.sh` (needs a clone of ShopTest, environment variable `SHOPTEST`). The test seals through the simulator, fetches the timestamp, stores to WORM, verifies with `ppc-verify` and plays through one fault each (wrong signature, foreign TSA key, forgotten lock). PPCShop uses AWS-LC, the simulators and `ppc-verify` use RustCrypto: two independent implementations check each other.

Provisionally accepted means: the simulator keeps to the contract, and its behaviour is fixed by tests. It does not mean that a provider has agreed. Still open are the choice of provider (V-39, O-09) and checking the contract against the provider's documentation.

[IF-13 · IT ticket system](ticketsystem.md) describes the ticket client and the receiver for notifications, tested with `ci/ticket-test.sh` against `ticket-sim`.

[IF-11 · M-Con](m-con.md) describes the planned client including feedback, size check and repetition.

Co-author: OpenAI Codex

## SD-10 · PPC-Seals v1 · 17.12.2026

Co-author: OpenAI Codex

Internal Rust API ppc_ledger::seals::Siegeldienst. [Contract](https://github.com/WPreier/ppc-sealservice/blob/main/docs/api.md) version 0.2.0. The service is in development. No active network transport, no credentials, no public shop routes. The mock runs only in the test, with synthetic data.

1. gesund checks GET /v1/gesund without authentication.
2. einreichen signs POST /v1/hashes with exactly one SHA-256, without document, name or reference. 202 only confirms acceptance. Later, in AP-11, store tenant, hash, log and index durably. If the response is lost, send the same hash with a new nonce.
3. nachweis signs GET /v1/nachweis/{hash}. Return 425, 429 and 503 with Retry-After to the queue. Stop on 401, reconcile on 404. Even with 200 the result stays Ungeprueft (unverified). Before release, independently verify the leaf, the inclusion, the checkpoint and both signatures. This does not replace daily seals, timestamps, WORM or CRA reports.

Run the mock from the repository with `cargo test --locked -p ppc-ledger --test seals`. Later implement Transport::senden with ppc-netz, TLS to seals.ppc.at without redirects, a time limit and at most 1 MiB when reading. Only after approval create a separate test tenant on the seal server with `sudo -u seal seal-api mandant anlegen "PPCShop Shoplab"`. Pass the UUID and the 32-byte key, shown once in hex, to Client::neu through protected service configuration. No secrets in Git, logs or chat. No automatic switch from the mock to the real log.
