> English version · [German source](../../../../../crates/ppc-cradipa/tests/daten/HERKUNFT.md)

# Origin of the test data

`cce-v0.1-vectors.json` is an unchanged copy of
`fixtures/cce-v0.1-vectors.json` from the public repository
[WPreier/CRADiPa](https://github.com/WPreier/CRADiPa), commit
`245668cf11170b3d0ff27ab12b519f301eb20428` (9.12.2026), licence Apache-2.0
(like PPCShop).

Purpose: `ppc-cradipa` must be able to read and write back each of the five
reference envelopes (CCE v0.1) without loss (test `cce_referenzvektoren`). If
CRADiPa changes the schema, the file is replaced with a new commit and this
note is updated. The checksum (SHA-256) is in the test.
