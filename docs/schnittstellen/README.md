# Schnittstellen zu den Siegeldiensten

Stand 9.12.2026, PPCShop 0.3.0. Diese drei Schnittstellen sind **Verträge aus Sicht von PPCShop**. Die Gegenseite ist vorerst ein Simulator in ShopTest, der den Vertrag **provisorisch akzeptiert** und gleich umsetzt. Ein echter Anbieter muss den Vertrag erfüllen oder es braucht eine Anpassung im Adapter (neue Fassung dieses Dokuments).

| Nr. | Schnittstelle | Echte Gegenseite | Provisorische Gegenseite | ShopPlan |
|---|---|---|---|---|
| SD-01 | [Signierdienst Protokoll v1](signierdienst.md) | `ppc-signer dienst` auf der Signier-VM | `signier-sim` (ShopTest) | Kap. 06, O-32 |
| SD-02 | [Zeitstempel RFC 3161](zeitstempel.md) | qualifizierter Vertrauensdiensteanbieter (eIDAS) | `tsa-sim` (ShopTest) | Kap. 06, O-21, V-39 |
| SD-03 | [WORM-Ablage S3 Object Lock](worm.md) | Objektspeicher mit Object Lock COMPLIANCE | `worm-sim` (ShopTest) | Kap. 40, O-09, V-08 |
| SD-04 bis SD-09 | [CRADiPa: Produktdaten, Packplatz/EPR, Meldungen, Pass, Siegel, MCP](cradipa.md) | `cradipa-edge` (CRADiPa, offen) | keine: echtes CRADiPa auf festem Commit (`ci/cradipa-test.sh`) | Kap. 50, O-104 bis O-106 |

Prüfung beider Seiten: `ci/sim-test.sh` (braucht einen Klon von ShopTest, Umgebung `SHOPTEST`). Der Test siegelt über den Simulator, holt den Zeitstempel, legt im WORM ab, prüft mit `ppc-verify` und spielt je eine Störung durch (falsche Signatur, fremder TSA-Schlüssel, vergessene Sperre). PPCShop nutzt AWS-LC, die Simulatoren und `ppc-verify` RustCrypto: zwei unabhängige Umsetzungen prüfen einander.

Provisorisch akzeptiert heißt: der Simulator hält sich an den Vertrag, und das Verhalten ist durch Tests festgehalten. Es heißt nicht, dass ein Anbieter zugestimmt hat. Offen bleiben Anbieterwahl (V-39, O-09) und die Prüfung des Vertrags gegen dessen Dokumentation.

[IF-11 · M-Con](m-con.md) beschreibt den geplanten Client einschließlich Rückmeldungen, Größenprüfung und Wiederholung.

Co-Autor: OpenAI Codex
