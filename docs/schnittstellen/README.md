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

[IF-13 · IT-Ticketsystem](ticketsystem.md) beschreibt den Ticket-Client und den Empfang der Rückmeldungen, geprüft mit `ci/ticket-test.sh` gegen `ticket-sim`.

[IF-11 · M-Con](m-con.md) beschreibt den geplanten Client einschließlich Rückmeldungen, Größenprüfung und Wiederholung.

Co-Autor: OpenAI Codex

## SD-10 · PPC-Seals v1 · 17.12.2026

Co-Autor: OpenAI Codex

Interne Rust-API ppc_ledger::seals::Siegeldienst. [Vertrag](https://github.com/WPreier/ppc-sealservice/blob/main/docs/api.md) Stand 0.2.0. Der Dienst ist in Entwicklung. Kein aktiver Netzwerktransport, keine Zugangsdaten, keine öffentlichen Shop-Routen. Der Mock läuft ausschließlich im Test mit synthetischen Daten.

1. gesund prüft GET /v1/gesund ohne Authentifizierung.
2. einreichen signiert POST /v1/hashes mit genau einem SHA-256, ohne Beleg, Namen oder Referenz. 202 liefert nur die Annahme. Später in AP-11 Mandant, Hash, Log und Index dauerhaft sichern. Nach Antwortverlust denselben Hash mit neuer Nonce senden.
3. nachweis signiert GET /v1/nachweis/{hash}. 425, 429 und 503 mit Retry-After an die Warteschlange zurückgeben. 401 stoppen, 404 abgleichen. Auch bei 200 bleibt das Ergebnis Ungeprueft. Vor Freigabe Blatt, Einschluss, Checkpoint und beide Signaturen unabhängig prüfen. Kein Ersatz für Tagessiegel, Zeitstempel, WORM oder CRA-Meldungen.

Mock aus dem Repository mit `cargo test --locked -p ppc-ledger --test seals`. Später Transport::senden mit ppc-netz, TLS zu seals.ppc.at ohne Weiterleitungen, Frist und maximal 1 MiB beim Lesen implementieren. Nur nach Freigabe eigenen Testmandanten auf dem Siegelserver mit `sudo -u seal seal-api mandant anlegen "PPCShop Shoplab"` anlegen. UUID und einmal angezeigten 32-Byte-Schlüssel aus Hex über geschützte Dienstkonfiguration an Client::neu geben. Keine Geheimnisse im Git, Log oder Chat. Kein automatischer Wechsel vom Mock zum echten Log.
