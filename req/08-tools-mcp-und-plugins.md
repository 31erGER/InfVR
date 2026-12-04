# 08 — Tools, MCP und Plugins

Präfixe `MCP` (Anbindung externer Tool-Server und Tool-Aufrufe im Chat) und `PLG` (Plugin-System). Tool-Aufrufe über die APIs siehe `10`–`12`.

Quellenbasis: <https://lmstudio.ai/docs/app/mcp>, <https://lmstudio.ai/docs/typescript/plugins>, Release Notes 0.3.17–0.4.10, Repository `lmstudio-ai/lmstudio-js`.

## MCP-Host

### MCP-001 — MCP-Server einbinden
- **Priorität:** SOLL  ·  **Engine-Bezug:** neutral  ·  **Status:** Entwurf
- **Anforderung:** Die Anwendung MUSS als MCP-Host lokale und entfernte MCP-Server einbinden und deren Tools den Modellen im Chat bereitstellen.
- **Akzeptanzkriterien:**
  - AK1: GEGEBEN ein konfigurierter lokaler Server (Befehl, Argumente, Umgebungsvariablen), WENN er im Chat aktiviert ist, DANN stehen seine Tools dem Modell zur Verfügung.
  - AK2: GEGEBEN ein konfigurierter entfernter Server (URL, Header), DANN gilt dasselbe.
  - AK3: WENN ein Server aktiviert ist, DANN sind seine Tool-Definitionen im Kontextfüllstand eingerechnet.
- **Quelle:** https://lmstudio.ai/docs/app/mcp · https://lmstudio.ai/blog/lmstudio-v0.3.17

### MCP-002 — Konfigurationsdatei
- **Priorität:** SOLL  ·  **Engine-Bezug:** neutral  ·  **Status:** Entwurf
- **Anforderung:** Die Anwendung MUSS MCP-Server aus einer JSON-Datei im Datenverzeichnis lesen, deren Format der verbreiteten `mcpServers`-Notation entspricht, und diese Datei in der GUI bearbeitbar machen.
- **Akzeptanzkriterien:**
  - AK1: WENN die Datei im eingebauten Editor gespeichert wird, DANN werden neue Server ohne Neustart verfügbar und entfernte Einträge verschwinden.
  - AK2: FALLS die Datei kein gültiges JSON ist, DANN zeigt der Editor den Fehler und die bisherige Konfiguration bleibt aktiv.
  - AK3: WENN eine für andere MCP-Hosts geschriebene `mcpServers`-Konfiguration eingefügt wird, DANN funktioniert sie unverändert.
- **Details:** Referenz: `~/.lmstudio/mcp.json`; je Server `command`/`args`/`env` oder `url`/`headers`, optional `timeout` (ms je Tool-Aufruf).
- **Abhängigkeiten:** APP-024
- **Quelle:** https://lmstudio.ai/docs/app/mcp · https://lmstudio.ai/blog/lmstudio-v0.3.18

### MCP-003 — Start bei Bedarf
- **Priorität:** SOLL  ·  **Engine-Bezug:** neutral  ·  **Status:** Entwurf
- **Anforderung:** Die Anwendung MUSS MCP-Server erst starten, wenn sie benötigt werden, und jeden Server in einem eigenen Prozess ausführen.
- **Akzeptanzkriterien:**
  - AK1: GEGEBEN konfigurierte, aber in keinem Chat aktivierte Server, WENN die Anwendung startet, DANN läuft kein Serverprozess.
  - AK2: FALLS ein Serverprozess abstürzt, DANN bleiben Anwendung und andere Server unbeeinträchtigt und der Fehler wird angezeigt.
- **Quelle:** https://lmstudio.ai/blog/0.4.0

### MCP-004 — Installation per Deeplink
- **Priorität:** KANN  ·  **Engine-Bezug:** neutral  ·  **Status:** Entwurf
- **Anforderung:** WENN ein MCP-Installationslink geöffnet wird, MUSS die Anwendung die enthaltene Serverkonfiguration anzeigen und nach Bestätigung in die Konfigurationsdatei übernehmen.
- **Akzeptanzkriterien:**
  - AK1: WENN der Link geöffnet wird, DANN sind Name, Befehl bzw. URL und Umgebungsvariablen vor der Übernahme sichtbar.
  - AK2: WENN abgelehnt wird, DANN bleibt die Konfiguration unverändert.
- **Abhängigkeiten:** APP-013
- **Quelle:** https://lmstudio.ai/docs/app/mcp/deeplink

### MCP-005 — OAuth für entfernte Server
- **Priorität:** KANN  ·  **Engine-Bezug:** neutral  ·  **Status:** Entwurf
- **Anforderung:** WO ein entfernter MCP-Server OAuth verlangt, MUSS die Anwendung den Anmeldeablauf im Browser durchführen und das Token sicher speichern.
- **Akzeptanzkriterien:**
  - AK1: WENN ein solcher Server erstmals verwendet wird, DANN öffnet sich der Browser zur Anmeldung und nach Erfolg ist der Server als angemeldet gekennzeichnet.
  - AK2: WENN „Abmelden" gewählt wird, DANN ist das gespeicherte Token entfernt.
  - AK3: WENN in der Konfiguration eigene Client-Zugangsdaten hinterlegt sind, DANN werden diese verwendet.
- **Details:** Seit 0.4.10; lokaler Callback auf Loopback-Adresse.
- **Quelle:** https://lmstudio.ai/docs/integrations/mcp-remote · https://lmstudio.ai/changelog/lmstudio-v0.4.10

### MCP-006 — Server verwalten
- **Priorität:** SOLL  ·  **Engine-Bezug:** neutral  ·  **Status:** Entwurf
- **Anforderung:** Die GUI MUSS je MCP-Server den Zustand anzeigen sowie Neustart und Aktualisieren der Tool-Liste anbieten.
- **Akzeptanzkriterien:**
  - AK1: WENN „Neustart" gewählt wird, DANN wird der Serverprozess beendet und neu gestartet.
  - AK2: WENN „Tools aktualisieren" gewählt wird, DANN wird die Tool-Liste neu vom Server abgerufen.
  - AK3: FALLS ein Tool-Aufruf das konfigurierte Zeitlimit überschreitet, DANN wird er abgebrochen und dem Modell als Fehler gemeldet.
- **Quelle:** https://lmstudio.ai/blog/lmstudio-v0.3.18

## Tool-Aufrufe im Chat

### MCP-010 — Darstellung von Tool-Aufrufen
- **Priorität:** SOLL  ·  **Engine-Bezug:** neutral  ·  **Status:** Entwurf
- **Anforderung:** WENN ein Modell ein Tool aufruft, MUSS die GUI Tool-Name, Argumente und Ergebnis als eigenen Block im Chat anzeigen.
- **Akzeptanzkriterien:**
  - AK1: SOLANGE das Modell die Argumente erzeugt, erscheinen sie fortlaufend.
  - AK2: WENN das Tool ein Ergebnis liefert, DANN wird es im Block angezeigt und das Modell setzt mit diesem Ergebnis fort.
  - AK3: WENN das Ergebnis ein Bild enthält, DANN wird es dargestellt.
  - AK4: FALLS der Aufruf fehlschlägt, DANN wird der Fehler angezeigt und dem Modell mitgeteilt.
- **Quelle:** https://lmstudio.ai/blog/lmstudio-v0.3.17 · https://lmstudio.ai/blog/0.4.0

### MCP-011 — Bestätigung vor der Ausführung
- **Priorität:** MUSS  ·  **Engine-Bezug:** neutral  ·  **Status:** Entwurf
- **Anforderung:** WENN ein Modell ein Tool aufrufen will, MUSS die GUI vor der Ausführung die Zustimmung des Benutzers einholen, sofern das Tool nicht dauerhaft freigegeben ist.
- **Akzeptanzkriterien:**
  - AK1: WENN ein nicht freigegebenes Tool angefordert wird, DANN erscheint ein Dialog mit Tool-Name und Argumenten; ohne Zustimmung wird nichts ausgeführt.
  - AK2: WENN der Benutzer die Argumente im Dialog ändert und zustimmt, DANN wird das Tool mit den geänderten Argumenten ausgeführt.
  - AK3: WENN „immer erlauben" gewählt wird, DANN entfällt der Dialog für dieses Tool künftig.
  - AK4: WENN abgelehnt wird, DANN erhält das Modell eine Ablehnung als Ergebnis.
- **Quelle:** https://lmstudio.ai/blog/lmstudio-v0.3.17

### MCP-012 — Verwaltung der Freigaben
- **Priorität:** MUSS  ·  **Engine-Bezug:** neutral  ·  **Status:** Entwurf
- **Anforderung:** Die GUI MUSS alle dauerhaft erteilten Tool-Freigaben auflisten und einzeln widerrufbar machen.
- **Akzeptanzkriterien:**
  - AK1: WENN eine Freigabe widerrufen wird, DANN erscheint beim nächsten Aufruf dieses Tools wieder der Bestätigungsdialog.
  - AK2: WENN der globale Schalter „nie nachfragen" aktiviert werden soll, DANN verlangt die GUI zuvor eine ausdrückliche Risikobestätigung.
- **Quelle:** https://lmstudio.ai/blog/lmstudio-v0.3.17 · UI-Texttabelle (settings.json)

## Plugin-System

### PLG-001 — Plugins als Erweiterungspunkt
- **Priorität:** KANN  ·  **Engine-Bezug:** neutral  ·  **Status:** Entwurf
- **Anforderung:** Die Anwendung MUSS durch Plugins erweiterbar sein, die in einer mitgelieferten Laufzeitumgebung ausgeführt werden, ohne dass der Benutzer eine eigene installieren muss.
- **Akzeptanzkriterien:**
  - AK1: GEGEBEN ein System ohne installierte JavaScript-Laufzeit, WENN ein Plugin installiert und aktiviert wird, DANN funktioniert es.
  - AK2: WENN ein Plugin installiert wird, DANN werden seine deklarierten Abhängigkeiten automatisch bezogen; Installationsskripte der Abhängigkeiten werden nicht ausgeführt.
  - AK3: WENN ein Plugin im Chat aktiviert, deaktiviert oder deinstalliert wird, DANN wirkt dies ohne Neustart.
- **Details:** Referenz: JS/TS auf gebündeltem Node.js; Manifest `manifest.json` mit `type`, `runner`, `owner`, `name`, `revision`. Plugins sind in der Referenz als Beta gekennzeichnet.
- **Quelle:** https://lmstudio.ai/docs/typescript/plugins · https://lmstudio.ai/docs/typescript/plugins/dependencies

### PLG-002 — Plugin-Typ: Tool-Anbieter
- **Priorität:** KANN  ·  **Engine-Bezug:** neutral  ·  **Status:** Entwurf
- **Anforderung:** Ein Plugin MUSS dem Modell eine Liste von Tools mit Name, Beschreibung, Parameterschema und Implementierung bereitstellen können.
- **Akzeptanzkriterien:**
  - AK1: GEGEBEN ein aktiviertes Tool-Plugin, WENN das Modell eines seiner Tools aufruft, DANN wird die Implementierung mit den validierten Argumenten ausgeführt und das Ergebnis an das Modell zurückgegeben.
  - AK2: WENN die Implementierung eine Statusmeldung absetzt, DANN sieht sie der Benutzer, das Modell jedoch nicht.
  - AK3: WENN der Benutzer die Generierung abbricht, DANN erhält die Implementierung ein Abbruchsignal.
  - AK4: Tool-Aufrufe aus Plugins unterliegen derselben Bestätigung wie MCP-011.
- **Abhängigkeiten:** MCP-011
- **Quelle:** https://lmstudio.ai/docs/typescript/plugins/tools-provider

### PLG-003 — Plugin-Typ: Prompt-Vorverarbeiter
- **Priorität:** KANN  ·  **Engine-Bezug:** neutral  ·  **Status:** Entwurf
- **Anforderung:** Ein Plugin MUSS die Benutzernachricht vor der Übergabe an das Modell verändern können.
- **Akzeptanzkriterien:**
  - AK1: WENN der Benutzer sendet, DANN erhält der Vorverarbeiter die aktuelle Benutzernachricht und seine Rückgabe ersetzt sie im Verlauf.
  - AK2: GEGEBEN mehrere Vorverarbeiter, DANN werden sie nacheinander angewendet.
  - AK3: SOLANGE ein Vorverarbeiter läuft, kann er Status- und Fortschrittsmeldungen in der GUI anzeigen.
  - AK4: WENN ein Vorverarbeiter Quellenangaben registriert, DANN erscheinen sie an der Antwort.
- **Quelle:** https://lmstudio.ai/docs/typescript/plugins/prompt-preprocessor

### PLG-004 — Plugin-Typ: Generator
- **Priorität:** KANN  ·  **Engine-Bezug:** neutral  ·  **Status:** Entwurf
- **Anforderung:** Ein Plugin MUSS die Texterzeugung anstelle eines lokalen Modells übernehmen können.
- **Akzeptanzkriterien:**
  - AK1: WENN ein Generator-Plugin installiert ist, DANN erscheint es in der Modellauswahl.
  - AK2: WENN es gewählt ist und eine Nachricht gesendet wird, DANN stammt die gestreamte Antwort vom Plugin; die GUI weist darauf hin, dass das geladene lokale Modell nicht verwendet wird.
  - AK3: WENN der Generator Tool-Aufrufe meldet, DANN werden sie wie Tool-Aufrufe eines Modells behandelt.
- **Details:** Anwendungsfall: Anbindung externer Modell-APIs.
- **Quelle:** https://lmstudio.ai/docs/typescript/plugins/generator

### PLG-005 — Plugin-Konfiguration
- **Priorität:** KANN  ·  **Engine-Bezug:** neutral  ·  **Status:** Entwurf
- **Anforderung:** Ein Plugin MUSS eigene Einstellfelder deklarieren können, die die GUI als Formular darstellt, getrennt nach Geltung je Chat und anwendungsweit.
- **Akzeptanzkriterien:**
  - AK1: WENN ein Plugin Felder der Typen Text, Zahl, Wahrheitswert, Textliste oder Auswahl deklariert, DANN stellt die GUI passende Eingabeelemente mit Beschriftung und Hinweis dar.
  - AK2: WENN ein Textfeld als geschützt deklariert ist, DANN wird sein Inhalt maskiert angezeigt.
  - AK3: WENN ein anwendungsweites Feld geändert wird, DANN gilt der Wert in allen Chats.
- **Quelle:** https://lmstudio.ai/docs/typescript/plugins/custom-configuration

### PLG-006 — Abschottung von Plugins
- **Priorität:** KANN  ·  **Engine-Bezug:** neutral  ·  **Status:** Entwurf
- **Anforderung:** Ein Plugin MUSS in seinem Manifest deklarieren können, dass es in einer abgeschotteten Umgebung mit eingeschränktem Dateisystem- und Netzwerkzugriff läuft.
- **Akzeptanzkriterien:**
  - AK1: GEGEBEN ein Plugin mit auf bestimmte Hosts beschränktem Netzwerkzugriff, WENN es einen anderen Host kontaktiert, DANN schlägt der Zugriff fehl.
- **Details:** Nur im Manifest-Schema belegt *(nur Quellcode)*; Benutzerführung dazu *(unbestätigt)*.
- **Quelle:** https://github.com/lmstudio-ai/lmstudio-js/blob/main/packages/lms-shared-types/src/PluginManifest.ts

### PLG-007 — Mitgelieferte Plugins
- **Priorität:** KANN  ·  **Engine-Bezug:** neutral  ·  **Status:** Entwurf
- **Anforderung:** Die Anwendung MUSS die Dokumentverarbeitung (RAG) und einen abgeschotteten Code-Interpreter als vorinstallierte Plugins bereitstellen.
- **Akzeptanzkriterien:**
  - AK1: GEGEBEN eine frische Installation, DANN sind beide Plugins vorhanden und einzeln deaktivierbar.
- **Abhängigkeiten:** RAG-011
- **Quelle:** https://lmstudio.ai/blog/lmstudio-v0.3.18

Entwicklung und Veröffentlichung von Plugins: siehe CLI-042 und HUB-002.
