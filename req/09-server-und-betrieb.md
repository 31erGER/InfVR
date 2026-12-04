# 09 — Lokaler Server und Betrieb

Präfix `SRV`. Start, Erreichbarkeit, Absicherung, Modell-Lebenszyklus, Parallelität, Headless-Betrieb und Protokollierung des API-Servers. Die API-Verträge selbst stehen in `10`–`12`.

Quellenbasis: <https://lmstudio.ai/docs/developer/core/server> und Unterseiten, <https://lmstudio.ai/docs/developer/core/authentication>, <https://lmstudio.ai/docs/developer/core/ttl-and-auto-evict>, <https://lmstudio.ai/docs/developer/core/headless>, Release Notes.

## Start und Erreichbarkeit

### SRV-001 — Server starten und stoppen
- **Priorität:** MUSS  ·  **Engine-Bezug:** neutral  ·  **Status:** Entwurf
- **Anforderung:** Das System MUSS einen lokalen HTTP-Server bereitstellen, der über GUI und CLI gestartet und gestoppt werden kann.
- **Akzeptanzkriterien:**
  - AK1: WENN der Server in der GUI eingeschaltet wird, DANN wechselt der Status auf „läuft" und die Basis-URL wird angezeigt.
  - AK2: WENN der Server gestoppt wird, DANN nimmt der Port keine Verbindungen mehr an.
  - AK3: WENN die Anwendung neu startet, DANN wird der letzte Ein/Aus-Zustand des Servers wiederhergestellt.
- **Quelle:** https://lmstudio.ai/docs/developer/core/server · https://lmstudio.ai/docs/developer/core/headless

### SRV-002 — Port
- **Priorität:** MUSS  ·  **Engine-Bezug:** neutral  ·  **Status:** Entwurf
- **Anforderung:** Das System MUSS den Port des Servers einstellbar machen.
- **Akzeptanzkriterien:**
  - AK1: GEGEBEN keine Einstellung, DANN lauscht der Server auf Port 1234.
  - AK2: WENN ein Port zwischen 1 und 65535 gesetzt wird, DANN lauscht der Server nach Neustart des Servers dort.
  - AK3: FALLS der Port belegt ist, DANN startet der Server nicht und meldet die Ursache.
- **Quelle:** https://lmstudio.ai/docs/developer/core/server/settings

### SRV-003 — Bindung an Netzwerkschnittstellen
- **Priorität:** MUSS  ·  **Engine-Bezug:** neutral  ·  **Status:** Entwurf
- **Anforderung:** Der Server MUSS standardmäßig nur an die Loopback-Adresse binden und nur auf ausdrückliche Einstellung im lokalen Netz erreichbar sein.
- **Akzeptanzkriterien:**
  - AK1: GEGEBEN die Standardeinstellung, WENN ein anderer Rechner im Netz den Port anspricht, DANN kommt keine Verbindung zustande.
  - AK2: WENN „im lokalen Netz bereitstellen" aktiviert wird, DANN ist der Server von anderen Rechnern erreichbar und die GUI zeigt die Netzadresse.
  - AK3: WENN die Netzfreigabe aktiviert wird und Authentifizierung aus ist, DANN weist die GUI auf das Risiko hin.
- **Abhängigkeiten:** SRV-010
- **Quelle:** https://lmstudio.ai/docs/developer/core/server/serve-on-network

### SRV-004 — CORS
- **Priorität:** SOLL  ·  **Engine-Bezug:** neutral  ·  **Status:** Entwurf
- **Anforderung:** Der Server MUSS Cross-Origin-Anfragen standardmäßig ablehnen und auf Einstellung zulassen.
- **Akzeptanzkriterien:**
  - AK1: GEGEBEN die Standardeinstellung, WENN ein Browser eine Preflight-Anfrage stellt, DANN enthält die Antwort keine freigebenden CORS-Header.
  - AK2: WENN CORS aktiviert ist, DANN kann eine Webseite anderer Herkunft die API aufrufen.
- **Details:** Einschränkung auf bestimmte Ursprünge *(unbestätigt)*.
- **Quelle:** https://lmstudio.ai/docs/developer/core/server/settings

### SRV-005 — API-Familien auf einem Port
- **Priorität:** MUSS  ·  **Engine-Bezug:** neutral  ·  **Status:** Entwurf
- **Anforderung:** Der Server MUSS alle API-Familien über denselben Port anbieten.
- **Akzeptanzkriterien:**
  - AK1: GEGEBEN ein laufender Server, DANN sind unter derselben Basisadresse die OpenAI-kompatible API (`/v1/*`), die native REST-API (`/api/v1/*`), die Anthropic-kompatible API (`/v1/messages`) und die Verbindung für die SDKs erreichbar.
- **Abhängigkeiten:** OAI-001, API-001, ANT-001
- **Quelle:** https://lmstudio.ai/docs/developer

### SRV-006 — Serverübersicht in der GUI
- **Priorität:** SOLL  ·  **Engine-Bezug:** neutral  ·  **Status:** Entwurf
- **Anforderung:** Die GUI MUSS im Entwicklerbereich die unterstützten Endpunkte, die geladenen Instanzen mit Live-Status und kopierbare Aufrufbeispiele anzeigen.
- **Akzeptanzkriterien:**
  - AK1: WENN der Bereich geöffnet wird, DANN sind die Endpunkte nach API-Familie gruppiert aufgeführt.
  - AK2: SOLANGE eine Instanz eine Anfrage verarbeitet, zeigt ihr Eintrag erst den Fortschritt der Prompt-Verarbeitung und dann die Zahl erzeugter Tokens.
  - AK3: WENN an einer Instanz „cURL kopieren" gewählt wird, DANN enthält die Zwischenablage einen lauffähigen Aufruf mit korrektem Modellbezeichner und Port.
- **Quelle:** https://lmstudio.ai/blog/0.4.0 · UI-Texttabelle (developer.json)

## Authentifizierung

### SRV-010 — Authentifizierung per API-Token
- **Priorität:** MUSS  ·  **Engine-Bezug:** neutral  ·  **Status:** Entwurf
- **Anforderung:** WO „Authentifizierung erforderlich" aktiviert ist, MUSS der Server jede Anfrage ohne gültiges Token ablehnen.
- **Akzeptanzkriterien:**
  - AK1: GEGEBEN die Standardeinstellung (aus), WENN eine Anfrage ohne oder mit beliebigem Token eingeht, DANN wird sie bearbeitet.
  - AK2: GEGEBEN aktivierte Authentifizierung, WENN eine Anfrage ohne oder mit ungültigem Token eingeht, DANN antwortet der Server mit einem Authentifizierungsfehler und führt nichts aus.
  - AK3: GEGEBEN aktivierte Authentifizierung, WENN eine Anfrage `Authorization: Bearer <token>` mit gültigem Token trägt, DANN wird sie bearbeitet.
  - AK4: Die Prüfung gilt für alle API-Familien und die SDK-Verbindung.
- **Details:** Seit 0.4.0. `/v1/messages` akzeptiert zusätzlich `x-api-key`.
- **Quelle:** https://lmstudio.ai/docs/developer/core/authentication

### SRV-011 — Tokenverwaltung
- **Priorität:** MUSS  ·  **Engine-Bezug:** neutral  ·  **Status:** Entwurf
- **Anforderung:** Die GUI MUSS API-Tokens mit Namen und Berechtigungen anlegen, ändern und löschen lassen.
- **Akzeptanzkriterien:**
  - AK1: WENN ein Token angelegt wird, DANN wird sein Wert genau einmal angezeigt und ist danach nicht mehr abrufbar.
  - AK2: WENN ein Token gelöscht wird, DANN werden Anfragen damit ab sofort abgelehnt.
  - AK3: WENN Name oder Berechtigungen geändert werden, DANN bleibt der Tokenwert gültig.
- **Details:** Umfang der Berechtigungen ist nicht aufgezählt; belegt ist eine Berechtigung für MCP-Nutzung. Tokenformat und Ablauf *(unbestätigt)*.
- **Quelle:** https://lmstudio.ai/docs/developer/core/authentication · https://lmstudio.ai/blog/0.4.0

### SRV-012 — Absicherung serverseitiger Tools
- **Priorität:** MUSS  ·  **Engine-Bezug:** neutral  ·  **Status:** Entwurf
- **Anforderung:** Der Server MUSS die Nutzung von MCP-Servern über die API nur zulassen, wenn sie in den Servereinstellungen ausdrücklich freigeschaltet ist.
- **Akzeptanzkriterien:**
  - AK1: GEGEBEN die Standardeinstellung, WENN eine Anfrage einen in der Anfrage definierten entfernten MCP-Server benennt, DANN wird sie abgelehnt.
  - AK2: WENN „MCP je Anfrage erlauben" aktiv ist, DANN werden solche Anfragen ausgeführt.
  - AK3: GEGEBEN deaktivierte Authentifizierung, DANN lässt sich „Server aus der MCP-Konfigurationsdatei erlauben" nicht aktivieren.
  - AK4: GEGEBEN ein Token ohne MCP-Berechtigung, WENN eine Anfrage MCP-Server benennt, DANN wird sie abgelehnt.
- **Abhängigkeiten:** SRV-010, API-012
- **Quelle:** https://lmstudio.ai/docs/developer/core/server/settings · https://lmstudio.ai/docs/developer/core/mcp

## Modell-Lebenszyklus

### SRV-020 — Automatisches Entladen nach Leerlauf (TTL)
- **Priorität:** MUSS  ·  **Engine-Bezug:** neutral  ·  **Status:** Entwurf
- **Anforderung:** WENN eine Instanz mit Leerlaufzeit länger als diese Zeit keine Anfrage erhalten hat, MUSS das System sie entladen.
- **Akzeptanzkriterien:**
  - AK1: GEGEBEN eine bedarfsgesteuert geladene Instanz ohne ausdrückliche Angabe, DANN beträgt die Leerlaufzeit 60 Minuten.
  - AK2: WENN eine Anfrage eingeht, DANN beginnt die Leerlaufzeit neu.
  - AK3: WENN die auslösende Anfrage ein Feld `ttl` in Sekunden trägt, DANN gilt dieser Wert für die dadurch geladene Instanz.
  - AK4: GEGEBEN eine manuell oder per CLI ohne TTL geladene Instanz, DANN wird sie nicht automatisch entladen.
  - AK5: WENN die Einstellung „unbenutzte JIT-Modelle automatisch entladen" aus ist, DANN wird nicht automatisch entladen.
- **Quelle:** https://lmstudio.ai/docs/developer/core/ttl-and-auto-evict

### SRV-021 — Laden bei Bedarf (JIT)
- **Priorität:** MUSS  ·  **Engine-Bezug:** neutral  ·  **Status:** Entwurf
- **Anforderung:** WENN eine Inferenzanfrage ein lokal vorhandenes, aber nicht geladenes Modell benennt, MUSS der Server es vor der Bearbeitung laden.
- **Akzeptanzkriterien:**
  - AK1: GEGEBEN aktiviertes JIT-Laden, WENN eine Anfrage ein nicht geladenes Modell benennt, DANN wird es mit seinen Standard-Ladeeinstellungen geladen und die Anfrage danach beantwortet.
  - AK2: GEGEBEN deaktiviertes JIT-Laden, DANN antwortet der Server mit einem Fehler, dass das Modell nicht geladen ist.
  - AK3: FALLS das Modell lokal nicht vorhanden ist, DANN antwortet der Server mit einem Fehler „Modell nicht gefunden".
- **Details:** Standardmäßig an.
- **Abhängigkeiten:** MOD-020, LOAD-021
- **Quelle:** https://lmstudio.ai/docs/developer/core/ttl-and-auto-evict · https://lmstudio.ai/blog/lmstudio-v0.3.5

### SRV-022 — Verdrängung des vorherigen JIT-Modells
- **Priorität:** SOLL  ·  **Engine-Bezug:** neutral  ·  **Status:** Entwurf
- **Anforderung:** WO „nur das zuletzt per JIT geladene Modell behalten" aktiv ist, MUSS der Server vor einem JIT-Ladevorgang die zuvor per JIT geladene Instanz entladen.
- **Akzeptanzkriterien:**
  - AK1: GEGEBEN Modell A per JIT geladen, WENN eine Anfrage Modell B benennt, DANN wird A entladen und B geladen.
  - AK2: GEGEBEN Modell C manuell geladen, WENN eine Anfrage Modell B per JIT lädt, DANN bleibt C geladen.
  - AK3: WENN die Einstellung aus ist, DANN bleiben per JIT geladene Modelle bis zum Ablauf ihrer TTL geladen.
- **Details:** Standardmäßig an.
- **Quelle:** https://lmstudio.ai/docs/developer/core/ttl-and-auto-evict

## Parallelität

### SRV-030 — Parallele Verarbeitung von Anfragen
- **Priorität:** MUSS  ·  **Engine-Bezug:** neutral  ·  **Status:** Entwurf
- **Anforderung:** Der Server MUSS mehrere gleichzeitige Anfragen an dieselbe Instanz bis zur eingestellten Obergrenze parallel verarbeiten und weitere in eine Warteschlange stellen.
- **Akzeptanzkriterien:**
  - AK1: GEGEBEN eine Instanz mit Obergrenze 4, WENN vier Anfragen gleichzeitig eingehen, DANN beginnen alle vier ohne Wartezeit auf eine andere zu streamen.
  - AK2: WENN eine fünfte Anfrage eingeht, DANN wird sie bearbeitet, sobald ein Platz frei wird, und geht nicht verloren.
  - AK3: GEGEBEN Anfragen an verschiedene geladene Modelle, DANN werden sie unabhängig voneinander verarbeitet.
  - AK4: WENN der Zustand der Instanz abgefragt wird, DANN ist die Länge der Warteschlange ersichtlich.
- **Details:** Referenz: Continuous Batching. Grenzen der Warteschlange und Timeouts *(unbestätigt)*.
- **Abhängigkeiten:** LOAD-040
- **Quelle:** https://lmstudio.ai/docs/app/advanced/parallel-requests · https://lmstudio.ai/blog/lmstudio-v0.3.27

## Headless-Betrieb

### SRV-040 — Headless-Daemon
- **Priorität:** MUSS  ·  **Engine-Bezug:** neutral  ·  **Status:** Entwurf
- **Anforderung:** Das System MUSS als eigenständiger Daemon ohne grafische Oberfläche installierbar und betreibbar sein, mit vollem Funktionsumfang von Server, CLI und Modellverwaltung.
- **Akzeptanzkriterien:**
  - AK1: GEGEBEN ein System ohne Anzeigeserver, WENN der Daemon installiert und gestartet wird, DANN lassen sich Modelle herunterladen, laden und über die API nutzen.
  - AK2: WENN das Installationsskript ausgeführt wird, DANN ist danach die CLI verfügbar, ohne dass die Desktop-Anwendung installiert ist.
  - AK3: Der Daemon ist für Linux, macOS und Windows verfügbar.
- **Details:** Referenz: `llmster`, seit 0.4.0; Installation per Shell- bzw. PowerShell-Skript.
- **Abhängigkeiten:** CLI-032
- **Quelle:** https://lmstudio.ai/docs/developer/core/headless · https://lmstudio.ai/blog/0.4.0

### SRV-041 — Start bei Anmeldung
- **Priorität:** SOLL  ·  **Engine-Bezug:** neutral  ·  **Status:** Entwurf
- **Anforderung:** WO die Einstellung aktiv ist, MUSS die Desktop-Anwendung den Server bei der Anmeldung des Benutzers am Betriebssystem ohne Fenster starten.
- **Akzeptanzkriterien:**
  - AK1: GEGEBEN die aktive Einstellung und ein zuletzt eingeschalteter Server, WENN sich der Benutzer anmeldet, DANN ist der Server erreichbar, ohne dass ein Fenster erscheint.
- **Abhängigkeiten:** APP-023
- **Quelle:** https://lmstudio.ai/docs/developer/core/headless

### SRV-042 — Betrieb als Systemdienst
- **Priorität:** SOLL  ·  **Engine-Bezug:** neutral  ·  **Status:** Entwurf
- **Anforderung:** Der Daemon MUSS sich als Systemdienst betreiben lassen, der beim Systemstart den Daemon startet, optional ein Modell lädt und den Server startet.
- **Akzeptanzkriterien:**
  - AK1: GEGEBEN eine Dienstdefinition gemäß Dokumentation, WENN das System startet, DANN ist der Server ohne Benutzeranmeldung erreichbar.
  - AK2: WENN der Dienst gestoppt wird, DANN wird der Daemon sauber beendet.
- **Details:** Referenz: dokumentierte systemd-Unit mit den CLI-Schritten Daemon starten, Modell laden, Server starten.
- **Abhängigkeiten:** CLI-008
- **Quelle:** https://lmstudio.ai/docs/developer/core/headless_llmster

## Protokollierung

### SRV-050 — Entwicklerlogs
- **Priorität:** MUSS  ·  **Engine-Bezug:** neutral  ·  **Status:** Entwurf
- **Anforderung:** Die GUI MUSS die Serverereignisse fortlaufend in einer Logansicht anzeigen.
- **Akzeptanzkriterien:**
  - AK1: WENN eine Anfrage eingeht, DANN erscheinen Endpunkt, Modell und Ergebnis im Log.
  - AK2: SOLANGE ein Prompt verarbeitet wird, erscheint der Fortschritt im Log.
  - AK3: WENN die Logansicht als eigenes Fenster abgelöst wird, DANN bleibt sie beim Wechsel der Bereiche sichtbar.
  - AK4: FALLS ein JIT-Ladevorgang am Speicherschutz scheitert, DANN steht dies als Fehler im Log.
- **Quelle:** https://lmstudio.ai/blog/lmstudio-v0.3.6 · https://lmstudio.ai/blog/lmstudio-v0.3.31

### SRV-051 — Umfang der Protokollierung
- **Priorität:** SOLL  ·  **Engine-Bezug:** neutral  ·  **Status:** Entwurf
- **Anforderung:** Das System MUSS einstellbar machen, ob Prompts und Antworten protokolliert werden und in welchem Umfang Logs in Dateien geschrieben werden.
- **Akzeptanzkriterien:**
  - AK1: GEGEBEN „Prompts und Antworten protokollieren" aus, DANN enthalten Logs keine Nachrichteninhalte.
  - AK2: WENN der Datei-Logmodus auf „aus", „knapp" oder „vollständig" gestellt wird, DANN werden Logdateien entsprechend nicht, verkürzt oder vollständig geschrieben.
  - AK3: WENN „Logordner öffnen" gewählt wird, DANN öffnet sich das Verzeichnis der Logdateien.
- **Details:** Referenz: `~/.lmstudio/server-logs`. Exakte Bezeichnungen der Optionen *(unbestätigt)*.
- **Quelle:** https://lmstudio.ai/blog/lmstudio-v0.3.7 · UI-Texttabelle (developer.json)

### SRV-052 — Engine-Logs
- **Priorität:** KANN  ·  **Engine-Bezug:** neutral  ·  **Status:** Entwurf
- **Anforderung:** Das System MUSS die Protokollausgabe der Inference Engine getrennt einsehbar und in ihrer Ausführlichkeit einstellbar machen.
- **Akzeptanzkriterien:**
  - AK1: WENN der Log-Stream mit Quelle „Runtime" gestartet wird, DANN erscheinen die Meldungen der Engine.
- **Abhängigkeiten:** CLI-031
- **Quelle:** https://lmstudio.ai/blog/0.4.0 · https://lmstudio.ai/changelog/lmstudio-v0.4.20

## Fehlerverhalten

### SRV-060 — Einheitliches Fehlerformat
- **Priorität:** MUSS  ·  **Engine-Bezug:** neutral  ·  **Status:** Entwurf
- **Anforderung:** FALLS eine Anfrage nicht bearbeitet werden kann, MUSS der Server mit passendem HTTP-Status und einem maschinenlesbaren Fehlerobjekt im Format der jeweiligen API-Familie antworten.
- **Akzeptanzkriterien:**
  - AK1: FALLS der Anfragekörper ungültig ist, DANN ist der Status 4xx und das Fehlerobjekt nennt Typ und Meldung.
  - AK2: FALLS während eines Streams ein Fehler auftritt, DANN wird er als Ereignis im Stream gemeldet und der Stream ordnungsgemäß beendet.
  - AK3: Fehler der OpenAI-kompatiblen Endpunkte sind von offiziellen OpenAI-Clients als Fehler auswertbar.
- **Details:** Fehlertypen der nativen API: `invalid_request`, `model_not_found`, `mcp_connection_error`, `plugin_connection_error`, `not_implemented`, `job_not_found`, `internal_error`, `unknown`.
- **Quelle:** https://lmstudio.ai/docs/developer/rest/streaming-events · https://lmstudio.ai/blog/lmstudio-v0.3.18
