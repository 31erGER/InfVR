# 17 — Nichtfunktionale Anforderungen

Präfix `NFR`. Qualitätsmerkmale und Rahmenbedingungen, die die Referenz zusichert oder erkennbar einhält.

Die Referenz nennt keine quantitativen Leistungsziele. Wo ein Akzeptanzkriterium einen Schwellenwert braucht, ist er als *in der Spec festzulegen* markiert.

Lizenzhinweis zur Referenz (keine Anforderung): LM Studio ist seit 08.07.2025 für private und berufliche Nutzung kostenlos, aber proprietär; Weitergabe und Betrieb als Dienst sind ausgeschlossen. CLI, SDKs und die MLX-Engine sind quelloffen (MIT).

Quellenbasis: <https://lmstudio.ai/docs/app/offline>, <https://lmstudio.ai/docs/app/system-requirements>, <https://lmstudio.ai/app-privacy>, <https://lmstudio.ai/blog/free-for-work>.

## Lokalität und Datenschutz

### NFR-001 — Vollständiger Offline-Betrieb der Kernfunktionen
- **Priorität:** MUSS  ·  **Engine-Bezug:** neutral  ·  **Status:** Entwurf
- **Anforderung:** Das System MUSS Chat, Dokumentverarbeitung und den lokalen Server ohne Netzverbindung vollständig bereitstellen.
- **Akzeptanzkriterien:**
  - AK1: GEGEBEN ein Gerät ohne Netzverbindung mit mindestens einem lokalen Modell, WENN die Anwendung gestartet, ein Modell geladen, gechattet, ein Dokument befragt und die API aufgerufen wird, DANN funktionieren alle Schritte ohne Fehlermeldung.
  - AK2: Der Start der Anwendung verzögert sich ohne Netz um höchstens einen in der Spec festzulegenden Wert.
- **Quelle:** https://lmstudio.ai/docs/app/offline

### NFR-002 — Abgegrenzte Netzwerknutzung
- **Priorität:** MUSS  ·  **Engine-Bezug:** neutral  ·  **Status:** Entwurf
- **Anforderung:** Das System MUSS ausgehende Verbindungen ausschließlich für eine dokumentierte, abschließende Liste von Funktionen aufbauen.
- **Akzeptanzkriterien:**
  - AK1: WENN der ausgehende Verkehr während Chat, Dokumentverarbeitung und API-Betrieb mitgeschnitten wird, DANN enthält er keine Verbindung zu externen Hosts.
  - AK2: Ausgehende Verbindungen entstehen nur bei: Modellsuche, Modelldownload, Bezug von Engine-Paketen, Prüfung auf Aktualisierungen, Hub-Funktionen, Geräteverbund und vom Benutzer konfigurierten entfernten Tool-Servern.
- **Quelle:** https://lmstudio.ai/docs/app/offline

### NFR-003 — Inhalte verlassen das Gerät nicht
- **Priorität:** MUSS  ·  **Engine-Bezug:** neutral  ·  **Status:** Entwurf
- **Anforderung:** Das System MUSS Nachrichten, Chat-Verläufe und Dokumente ausschließlich lokal verarbeiten und speichern und darf sie nicht an den Hersteller oder Dritte übertragen.
- **Akzeptanzkriterien:**
  - AK1: WENN der gesamte ausgehende Verkehr einer Sitzung geprüft wird, DANN enthält er keine Nachrichten- oder Dokumentinhalte.
  - AK2: Bei der Prüfung auf Aktualisierungen werden nur Versions- und Plattformangaben übertragen; bei der Modellsuche nur der Suchbegriff.
  - AK3: Es werden keine Nutzungs- oder Verhaltensdaten erhoben.
- **Details:** Ausnahme sind vom Benutzer ausdrücklich eingerichtete Funktionen (entfernte MCP-Server, Generator-Plugins, Geräteverbund).
- **Quelle:** https://lmstudio.ai/app-privacy

## Sicherheit

### NFR-010 — Sichere Voreinstellungen des Servers
- **Priorität:** MUSS  ·  **Engine-Bezug:** neutral  ·  **Status:** Entwurf
- **Anforderung:** Das System MUSS in der Auslieferung so konfiguriert sein, dass der Server nur lokal erreichbar ist und keine Tools ohne Zustimmung ausgeführt werden.
- **Akzeptanzkriterien:**
  - AK1: GEGEBEN eine frische Installation, DANN sind Netzfreigabe, CORS und MCP-Nutzung über die API deaktiviert.
  - AK2: GEGEBEN eine frische Installation, DANN verlangt jeder Tool-Aufruf im Chat eine Bestätigung.
  - AK3: WENN eine dieser Voreinstellungen gelockert wird, DANN weist die GUI auf das Risiko hin.
- **Details:** Die Referenz bietet am lokalen Server kein TLS; verschlüsselter Fernzugriff erfolgt über den Geräteverbund. Ob das Zielprodukt TLS bietet, ist in der Spec zu entscheiden.
- **Abhängigkeiten:** SRV-003, SRV-004, SRV-012, MCP-011
- **Quelle:** https://lmstudio.ai/docs/developer/core/server/serve-on-network · https://lmstudio.ai/docs/app/mcp

### NFR-011 — Schutz von Geheimnissen
- **Priorität:** MUSS  ·  **Engine-Bezug:** neutral  ·  **Status:** Entwurf
- **Anforderung:** Das System MUSS API-Tokens, OAuth-Tokens und als geschützt deklarierte Plugin-Einstellungen so behandeln, dass sie nach der Eingabe weder in der GUI im Klartext noch in Logs erscheinen.
- **Akzeptanzkriterien:**
  - AK1: WENN ein API-Token angelegt wurde, DANN ist sein Wert später nicht mehr abrufbar.
  - AK2: WENN Logs und exportierte Chats durchsucht werden, DANN enthalten sie keine Tokenwerte.
- **Abhängigkeiten:** SRV-011, MCP-005, PLG-005
- **Quelle:** https://lmstudio.ai/docs/developer/core/authentication

## Plattformen

### NFR-020 — Unterstützte Plattformen der Desktop-Anwendung
- **Priorität:** MUSS  ·  **Engine-Bezug:** neutral  ·  **Status:** Entwurf
- **Anforderung:** Die Desktop-Anwendung MUSS auf macOS, Windows und Linux lauffähig sein.
- **Akzeptanzkriterien:**
  - AK1: Je unterstützter Plattform besteht die vollständige Abnahme-Testsuite der MUSS-Anforderungen.
- **Details:** Referenz:

  | Plattform | Architektur | Voraussetzung |
  |---|---|---|
  | macOS | Apple Silicon (Intel nicht unterstützt) | macOS 14.0+ |
  | Windows | x64, ARM64 | x64: AVX2 |
  | Linux | x64, ARM64 | Ubuntu 20.04+; x64: AVX2; AppImage und .deb |

  Welche Plattformen das Zielprodukt abdeckt, ist in der Spec zu entscheiden.
- **Quelle:** https://lmstudio.ai/docs/app/system-requirements

### NFR-021 — Mindestausstattung
- **Priorität:** SOLL  ·  **Engine-Bezug:** neutral  ·  **Status:** Entwurf
- **Anforderung:** Das System MUSS auf einem Gerät mit der dokumentierten Mindestausstattung ein kleines Modell laden und nutzbar ausführen.
- **Akzeptanzkriterien:**
  - AK1: GEGEBEN ein Gerät mit 16 GB RAM ohne dedizierte GPU, WENN ein Modell mit etwa 4 Milliarden Parametern in 4-Bit-Variante geladen wird, DANN ist ein Chat möglich.
  - AK2: FALLS die Hardware die Voraussetzungen nicht erfüllt, DANN meldet die Anwendung dies verständlich, statt abzustürzen.
- **Details:** Referenz: 16 GB RAM empfohlen (8 GB mit kleinen Modellen möglich), unter Windows 4 GB dedizierter VRAM empfohlen.
- **Quelle:** https://lmstudio.ai/docs/app/system-requirements

### NFR-022 — Parallelbetrieb von Desktop-Anwendung und Daemon
- **Priorität:** KANN  ·  **Engine-Bezug:** neutral  ·  **Status:** Entwurf
- **Anforderung:** WO Desktop-Anwendung und Headless-Daemon auf demselben Gerät installiert sind, MUSS die CLI eindeutig bestimmen, welche Instanz sie steuert.
- **Akzeptanzkriterien:**
  - AK1: GEGEBEN eine laufende Instanz, DANN steuert die CLI diese.
  - AK2: GEGEBEN keine laufende Instanz, DANN startet die CLI nach einer festen, dokumentierten Rangfolge.
- **Quelle:** https://github.com/lmstudio-ai/lms/blob/main/README.md *(nur Quellcode)*

## Bedienbarkeit und Betrieb

### NFR-030 — Reaktionsfähigkeit der Oberfläche unter Last
- **Priorität:** SOLL  ·  **Engine-Bezug:** neutral  ·  **Status:** Entwurf
- **Anforderung:** SOLANGE Modelle laden, generieren oder heruntergeladen werden, MUSS die GUI bedienbar bleiben.
- **Akzeptanzkriterien:**
  - AK1: SOLANGE eine Generierung läuft, reagieren Navigation, Scrollen und Abbruch innerhalb eines in der Spec festzulegenden Werts.
  - AK2: SOLANGE ein Modell lädt, lässt sich der Ladevorgang abbrechen.
- **Quelle:** https://lmstudio.ai/beta-releases

### NFR-031 — Transparenz der Leistung
- **Priorität:** MUSS  ·  **Engine-Bezug:** neutral  ·  **Status:** Entwurf
- **Anforderung:** Das System MUSS für jede Vorhersage dieselben Leistungskennzahlen über GUI, CLI, SDK und native REST-API bereitstellen.
- **Akzeptanzkriterien:**
  - AK1: WENN dieselbe Vorhersage über zwei Zugänge betrachtet wird, DANN stimmen Tokens pro Sekunde, Zeit bis zum ersten Token und Tokenzahlen überein.
- **Abhängigkeiten:** CHAT-060, SDK-015, API-001
- **Quelle:** https://lmstudio.ai/docs/developer/rest/chat

### NFR-032 — Konsistenz über alle Zugänge
- **Priorität:** MUSS  ·  **Engine-Bezug:** neutral  ·  **Status:** Entwurf
- **Anforderung:** Das System MUSS Modellbestand, geladene Instanzen und Einstellungen über GUI, CLI, SDK und APIs konsistent führen.
- **Akzeptanzkriterien:**
  - AK1: WENN ein Modell über einen Zugang geladen oder entladen wird, DANN zeigen alle anderen Zugänge den neuen Zustand ohne Neustart.
  - AK2: WENN ein Modell über einen Zugang heruntergeladen wird, DANN ist es über alle anderen nutzbar.
- **Quelle:** https://lmstudio.ai/docs/app/basics/lmstudio-vs-llmster-vs-lms

### NFR-033 — Abwärtskompatibilität von Benutzerdaten
- **Priorität:** SOLL  ·  **Engine-Bezug:** neutral  ·  **Status:** Entwurf
- **Anforderung:** WENN die Anwendung aktualisiert wird, MUSS sie Chats, Presets und Einstellungen früherer Versionen weiter lesen können.
- **Akzeptanzkriterien:**
  - AK1: GEGEBEN Daten einer Vorversion, WENN die neue Version startet, DANN sind Chats und Presets ohne Datenverlust verfügbar.
  - AK2: WENN eine Migration nötig ist, DANN erfolgt sie als Kopie und lässt die Ursprungsdaten unverändert.
- **Quelle:** https://lmstudio.ai/blog/lmstudio-v0.3.1 · https://lmstudio.ai/docs/app/presets

### NFR-040 — Zentrale Verwaltung in Organisationen
- **Priorität:** KANN  ·  **Engine-Bezug:** neutral  ·  **Status:** Entwurf
- **Anforderung:** WO das System in einer Organisation eingesetzt wird, MUSS es zentrale Anmeldung sowie die Freigabe zulässiger Modelle und Tool-Server durch die Organisation unterstützen.
- **Akzeptanzkriterien:**
  - AK1: GEGEBEN eine Organisationsrichtlinie mit Modellfreigaben, DANN lassen sich nur freigegebene Modelle herunterladen und laden.
- **Details:** *(unbestätigt)* — In der Referenz als Enterprise-Angebot angekündigt (SSO, Modell- und MCP-Freigaben, interner Netzwerk-Modell-Endpunkt seit 0.4.20), öffentlich aber nicht dokumentiert. Platzhalter; vor einer Spezifikation ist der Bedarf zu klären.
- **Quelle:** https://lmstudio.ai/work · https://lmstudio.ai/changelog/lmstudio-v0.4.20
