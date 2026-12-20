> English machine translation for review · Co-author OpenAI Codex · [German source](../../../docs/schnittstellen/README.md)

# Interfaces with the seal services

Situation at 9.12.2026, PPCShop 0.3.0. These three interfaces are: **Contracts from PPCShop perspective**. The opposite is for now a simulator in ShopTest, which **Provisionally accepted** and immediately implemented. A true provider must fulfil the contract or it needs to be adapted to the adapter (new version of this document).

| Nr. | Interface | Real Opposite | Provisional Counterpart | ShopPlan |
|---|---|---|---|---|
| SD-01 | [Signing service log v1](signierdienst.md) | `ppc-signer dienst` on the signier VM | `signier-sim` (ShopTest) | Kap. 06, O-32 |
| SD-02 | [Time stamp RFC 3161](zeitstempel.md) | qualified trust service providers (eIDAS) | `tsa-sim` (ShopTest) | Kap. 06, O-21, V-39 |
| SD-03 | [WORM S3 Object Lock File]](worm.md) | Object memory with Object Lock COMPLIANCE | `worm-sim` (ShopTest) | Kap. 40, O-09, V-08 |
| SD-04 to SD-09 | [CRADiPa: product data, packing space/EPR, messages, passport, seal, MCP](cradipa.md) | `cradipa-edge` (CRADiPa, open) | none: real CRADiPa on fixed commit (`ci/cradipa-test.sh`) | Chapters 50, O-104 to O-106 |

Examination by both sides: `ci/sim-test.sh` (needs a clone of ShopTest, environment `SHOPTEST`). The test is on the simulator, picks up the time stamp, deposits in the WORK, checks with `ppc-verify` and plays a fault (false signature, foreign TSA key, forgotten lock). PCCShop uses AWS-LC, the simulators and `ppc-verify` RustCrypto: two independent implementations are testing each other.

Provisionally accepted means: the simulator adheres to the contract, and the behavior is held by tests. It does not say that a provider has agreed. The choice of provider (V-39, O-09) and the examination of the contract against its documentation remain open.

[IF-11 · M-Con](m-con.md) describes the planned client including feedback, size check and repetition.

Co-author: OpenAI Codex

## SD-10 · PPC Seals v1 · 17.12.2026

Co-author: OpenAI Codex

Internal Rust API ppc_ledger::seals::Seal Service. [Contract](https://github.com/WPreier/ppc-sealservice/blob/main/docs/api.md) At 0.2. The service is in progress. No active network transport, no login data, no public shop routes. The mock runs exclusively in the test with synthetic data.

1. healthy checks GET /v1/healthy without authentication.
2. submit signed POST /v1/hashes with exactly one SHA-256, without any proof, name or reference. 202 only delivers the assumption. Later in AP-11, permanently secure client, hash, log and index. After loss of response send the same hash with new None.
3. proof signed GET /v1/promotion/{hash}. 425, 429 and 503 return with retry after to the queue. Stop 401, check 404. The result remains unaudited at 200. Check sheet, inclusion, checkpoint and both signatures independently before release. No replacement for tag seals, timestamps, WORM or CRA messages.

Mock from the repository with `cargo test --locked -p ppc-ledger --test seals`. Later transport: send with ppc net, TLS to seas.ppc.at without forwarding, deadline and maximum 1 MiB when reading implement. Only after sharing your own test client on the seal server with `sudo -u seal seal-api mandant anlegen "PPCShop Shoplab"` The UUID and once displayed 32-byte keys from Hex via protected service configuration to client::regiver. No secrets in the Git, log or chat. No automatic change from mock to real log.
