# ShopLab · Serverkonsole 0.8.13

Co-Autor OpenAI Codex · 20.12.2026

## Zugang

Als Administrator direkt oder per SSH mit Terminal anmelden. Für die Beispiele eine interaktive Root-Shell verwenden, etwa mit `sudo -i`. Das Programm prüft die Linux-Anmeldekennung, den Wechsel zum Dienstkonto, das steuernde Terminal, die Vordergrundgruppe und alle drei Standardkanäle. Der direkte Login als Dienstkonto, fehlende Anmeldekennung, Umleitungen und Hintergrundaufträge werden abgelehnt. Jede Aktion mit Eingabe bestätigen. Ein Terminal allein beweist keine menschliche Anwesenheit.

```sh
shopctl() { runuser -u shopdeploy -- env HOME=/home/shopdeploy /home/shopdeploy/shoplab/bin/shopctl "$@"; }
shopctl --help
shopctl users
shopctl keys
shopctl issue wolfgang --device-bound --reason "Idem Key"
```

Die Kennung als Bestätigung eintippen. Den einmalig angezeigten Code innerhalb von 15 Minuten in der internen Administration unter „Passkey einrichten“ verwenden. Der Browser bindet genau einen Schlüssel. Für iCloud die Option `--device-bound` weglassen. Bei einem neuen Code wird der alte für dieses Konto ungültig. Die Prüfung des Backup-Flags allein belegt keine Hardwareherkunft.

## Konten

```sh
shopctl create anna --name "Anna Beispiel" --level 1 --reason "New colleague"
shopctl edit anna --name "Anna Beispiel" --level 2 --reason "Catalogue"
shopctl lock anna --reason "Investigation"
shopctl unlock anna --reason "Identity verified"
shopctl revoke anna FINGERPRINT --reason "Lost device"
shopctl reset anna --reason "Replace all keys"
shopctl delete anna --reason "Offboarding"
```

Nur Beispiele. Keine echten Konten zu Testzwecken ändern. `create` stellt gleich einen Code aus. `revoke` benötigt den vollständigen Fingerabdruck aus `keys`. `reset` widerruft alle Passkeys, danach bei Bedarf `issue`. Ein separates TOTP-Verfahren gibt es bisher nicht. `delete` sperrt dauerhaft und ersetzt den Anzeigenamen. Kennung, Widerrufe und Prüfspur bleiben erhalten. Änderungen außer der Codeausgabe beenden Sitzungen und verwerfen offene Codes und Challenges. Kein letzter Zugang wird automatisch wiederhergestellt.

## Überwachung

`access`, `failures`, `sessions`, `activity`, `errors`, `alerts` zeigen Anmeldeereignisse, Ablehnungen, Sitzungen, Konsolenaktionen, Dienstwarnungen und Eskalationen. Die Quelladresse kann der interne Proxy sein. Ablehnungen sind Indizien und kein Beweis für einen Einbruch.

Drei aufeinanderfolgende zuordenbare Fehlversuche sperren zehn Minuten. Erfolg setzt nur die Fehlversuche zurück. Die zehnte Sperre bleibt bestehen. Manuelles Entsperren setzt beide Zähler zurück. Die Tabelle admin.alert hält zwei unabhängige Versandstände. Der Timer shoplab-alerts läuft minütlich. Internes SMTP über 192.168.191.215 Port 25 an helpdesk@ppc.at ist unverschlüsselt. Keine Geheimnisse im Nachrichtentext. Für die Ticket-API benötigt die geschützte Datei ~/shoplab/secrets/ticket.env die Variablen SHOPLAB_TICKET_HOST (HTTPS-Hostname), SHOPLAB_TICKET_CUSTOMER und SHOPLAB_TICKET_SECRET. Ohne diese Angaben bleibt das Ticket offen. Die Versandmarke bedeutet Annahme durch den Dienst, keine Zustellbestätigung.

## Betrieb und Grenzen

`database` zeigt Datenbanken und Größen. `create-db lab_test` erzeugt eine leere Testdatenbank. `backup` erzeugt einen komprimierten Dump mit Inhaltsprüfung. Das ersetzt keine Wiederherstellungsprobe. `optimize` führt VACUUM ANALYZE aus. `certificates` zeigt Zertifikatsdaten, `files` die veröffentlichten Dateien. Keine freien SQL-Befehle. Die Konsole benötigt den lokalen Podman-Kontext des Betreibers. Ein Systemadministrator mit Zugriff auf Podman oder Datenbankgeheimnisse kann die Anwendung umgehen. Für stärkere Trennung müssen Deployment, Datenbankbesitz und Konsolenkonto getrennt werden.

Englische Befehle für ppc-core ab 0.8.12 mit unverändertem Datenvertrag

```text
migrate  rollback  export-journal  calculate-prices  price-deadlines
expire-reservations  expire-orders  check-evidence  open-items  create-document  archive-documents  task-types
send-tickets  receive-tickets  check-ticket-system
```

Bisherige Befehle bleiben für bestehende Jobs gültig. Datenbankreparatur und Umzug, allgemeine Stammdatenänderungen, Datei- und Zertifikatswechsel erfordern noch eigene geprüfte Fachoperationen.

## CSV-Arbeitsbereich und Wartung

Die zehn Profile heißen customers, addresses, products, suppliers, stock, inventory, balances, prices, contracts und payments. Die Konsole liest und schreibt nur einfache Dateinamen in ~/shoplab/exchange. Der Ordner ist privat. Das Beispiel prüft Datensätze strukturell. Musterzeilen vor dem Import ersetzen. Die Bearbeitung verändert nur den Entwurf, nie gebuchte Geschäftsdaten.

```sh
shopctl template customers sample.csv
shopctl validate customers customers.csv
shopctl import customers customers.csv
shopctl rows customers
shopctl edit-row customers 1 firma "Beispiel GmbH"
shopctl export customers checked.csv
shopctl delete-row customers 1
```

`check-db` ruft pg_amcheck auf. Erst nach fachlicher Prüfung und Sicherung kann `reindex-db` Indizes nebenläufig erneuern. Keine automatische Reparatur fehlerhafter Geschäftsdaten. `clone-db lab_copy` kopiert die Datenbank in eine neue lokale Testdatenbank. `verify-backup lab_restore DATEI` prüft die Prüfsumme einer mit dieser Version erzeugten Sicherung und stellt sie in einer neuen Datenbank wieder her. Auch Testkopien enthalten personenbezogene Daten und müssen geschützt werden.

`check-cert shop` und `check-cert admin` prüfen Kette, Namen, Schlüsselzuordnung, Dateirechte und Restlaufzeit. `check-file www index.html` zeigt Größe und Prüfsumme. `export-file admin-web admin.js` erzeugt eine Kopie im Arbeitsbereich. Bilder und PDF-Dateien werden nur anhand des Dateianfangs vorgeprüft. Keine Freigabe zur Veröffentlichung.

## Abnahme vor dem Regelbetrieb

Lokal und mit SSH-Terminal testen. Aufrufe ohne Terminal und Umleitungen müssen abgewiesen werden. Einen Testbenutzer anlegen, den Code genau einmal einlösen, einen zweiten Schlüssel hinzufügen und den ersten widerrufen. Den Zugang sperren und eine bestehende Sitzung prüfen. Erst nach Identitätsprüfung entsperren. Für die automatisierten Tests nur eine Wegwerfdatenbank und simulierte Benachrichtigungsdienste verwenden.

## Weitere englische Befehle

```text
ppc-ledger seal <directory> | export-seals <directory> | seal-page <directory> <index.html> | published <file> <siegel_repo|worm> <target> | timestamp <directory> | store-worm <directory>
ppc-signer generate-key <id> <purpose> <directory> | seal <key.json> <state> | serve <address> <clients.json> <state> <key.json>... | secret
ppc-feed import <supplier> <file> | --version
ppc-verify vectors <file.json> | chain <export.jsonl> | seals <directory> <export.jsonl> <key.json>...
```

## SMTP-Lebenszeichen und Helpdesk

Das Testsystem ShopLab gehört zu PPC. Die Kundennummer ist die Zeichenkette `02`. Die weiteren Zuordnungen sind `01` Malama und `03` KMB. Der interne Server kmbhelp hat die Adresse 192.168.36.55. Für die API gilt der dokumentierte HTTPS-Name helpdesk.kmbcloud.at. Bei falschem Zertifikat oder fehlendem Partnerschlüssel bleibt das Ticket in der Warteschlange.

Der Benutzertimer `shoplab-heartbeat.timer` prüft alle fünf Minuten. Nach 23 Stunden und 45 Minuten seit der letzten erfolgreichen SMTP-Übergabe sendet der Dienst erneut. Bei einem Fehler wiederholt er den Versuch beim nächsten Lauf. Kontrollieren mit `systemctl --user status shoplab-heartbeat.timer` und `journalctl --user -u shoplab-heartbeat.service` im Dienstkonto. Ein laufender Server und erreichbares SMTP sind erforderlich.

Für Grok auf dem Empfängerpostfach den Absender shoplab@ppc.at, Empfänger helpdesk@ppc.at, Betreff `[ShopLab][PPC-02] SMTP heartbeat` und Kopf `X-PPC-Event: smtp-heartbeat` abgleichen. Nach 24 Stunden ohne neue Nachricht warnen. Message-ID zur Duplikaterkennung verwenden. Der Test belegt weder Ticketanlage noch Zustellung anderer Nachrichten.
