# Interne Passkey-Probe · 20.12.2026

Co-Autor: OpenAI Codex

Dieser Entwurf bleibt außerhalb des öffentlichen Shop-Webroots. Nur index.html und admin.js für eine getrennte, geschützte Admin-Origin vorsehen. Keine Weiterleitung der Admin-API über die öffentliche Shop-Domain. Vor Betrieb Browserzugang auf das Büronetz begrenzen und die Vertrauensgrenze am Proxy prüfen.

Für den Test eine leere temporäre Datenbank migrieren, dort per ppc-admin einrichten probe Testkonto das erste Konto erstellen und nur diese Testinstanz mit RP-ID admin.example.test und Origin https://admin.example.test über einen SSH-Tunnel an 127.0.0.1:19865 bereitstellen. Einrichtungscode ausschließlich über die Prozessvariable SHOPLAB_PROBE zuführen. Mit Edge und playwright-core im Node-Suchpfad node betrieb/admin/test.cjs ausführen. Anschließend Tunnel und Testinstanz beenden und die Wegwerfdatenbank entfernen.

Der Test stellt die Browser-Origin über Playwright bereit. Ein virtueller CTAP2-Schlüssel registriert sich und meldet das Testkonto an. Die echte API prüft die Anmeldung. Der Test liest die Kontostufe und meldet die Sitzung ab. Browser-Speicher bleibt leer. Die Probe belegt weder echte Hardware noch die Absicherung einer produktiven Admin-Origin. Eine Live-Bereitstellung erfolgt separat.
