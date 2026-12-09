# sedat-kern: Befund vom 9.12.2026

ShopPlan Kap. 02 und 41 sehen `sedat-kern` als **versioniertes gemeinsames Crate aus dem sedat-Repository** vor (TLS mit aws-lc-rs, ACME DNS-01, Limits, Sperren, Audit-Log, Prometheus; dazu Landlock und seccomp laut Kap. 14). Geprüft wurde [WPreier/sedat](https://github.com/WPreier/sedat) auf Stand `fbd58b3` (Version 0.2.14, 8.12.2026).

## Was es gibt

sedat ist **ein** Crate mit Bibliothek (`src/lib.rs`, Name `sedat`) und Programm. Öffentliche Module, die PPCShop nutzen kann:

| Modul | Inhalt | Nutzen für PPCShop |
|---|---|---|
| `sedat::tls` | `ensure_crypto_provider()`, `offers_hybrid_pq_kx()`, Server-TLS aus PEM, `serve_https` | Server-TLS für interne Dienste (Admin-API, Zustell-API) ab Woche 5 |
| `sedat::hardening` | `drop_privileges`, `apply_sandbox`, seccomp-Filter, `sd_notify_ready`/`watchdog` | Härtung jedes PPCShop-Dienstes (Kap. 14 Punkt 1) |
| `sedat::limits` | Raten, Sperren, geteilte Sperrliste | Grenzen in ppc-edge |
| `sedat::audit` | Audit-Senke | Audit-Log der Dienste |
| `sedat::acme` | ACME DNS-01 | Zertifikat für die Datenbank (Kap. 05), später |

## Lücken gegenüber dem Plan

| Nr. | Lücke | Folge | Vorschlag |
|---|---|---|---|
| SK-1 | Kein eigenes Crate `sedat-kern`. Wer die Bibliothek nimmt, bekommt den ganzen Proxy mit (hyper, ACME-Client, Admin, HTTP/3 optional). | größere Abhängigkeit und SBOM als nötig | in sedat einen Workspace mit `sedat-kern` (tls, hardening, limits, audit) und `sedat` (Programm) anlegen |
| SK-2 | Keine Git-Tags oder Releases. | PPCShop kann nur auf einen Commit festlegen, nicht auf eine Version (Kap. 14 Punkt 6: „Sicherheitskorrekturen in jedem Release abgleichen“) | je Version ein Tag `v0.2.14` usw. |
| SK-3 | Edition 2021, Mindestversion Rust 1.75; PPCShop braucht Edition 2024 und Rust 1.88. | kein Problem für die Nutzung, nur uneinheitlich | bei Gelegenheit angleichen |
| SK-4 | Für TLS-Clients (z. B. Dienst zur Datenbank) bietet sedat nichts. | PPCShop hat dafür eigenen Code (`ppc_db::verbindung`) | so lassen oder später nach `sedat-kern` verschieben |
| SK-5 | Plan nennt sedat **0.2.10** (geprüft 8.12.2026), das Repository ist bei **0.2.14**. | Stand im Plan veraltet | 0.2.11 bis 0.2.14 sind Rate-Limit je Route, passive Gesundheitsprüfung, Lizenz nur Apache-2.0, Titel, Herstellerangaben: kein Widerspruch zum Plan; Kap. 28 bei der nächsten Planfassung auf 0.2.14 setzen |

## Entscheidung für Stufe 0

PPCShop hat in Stufe 0 noch keinen HTTP-Dienst. `sedat-kern` wird deshalb erst mit dem ersten Dienst (Admin-API, Woche 5) eingebunden: als Git-Abhängigkeit auf einen festen Commit bzw. Tag, in `deny.toml` freigegeben. Bis dahin ist nichts eingebunden.
