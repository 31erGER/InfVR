# 15 — Runtimes und Hardware

Präfixe `RT` (Verwaltung der Inference Engines) und `HW` (Hardware-Erkennung). Engine-Parameter beim Laden stehen in `05`.

Quellenbasis: Release Notes 0.3.0–0.4.29, <https://lmstudio.ai/docs/cli/runtime>, <https://lmstudio.ai/docs/app/system-requirements>, UI-Texttabelle (`developer.json`), Repository `lmstudio-ai/mlx-engine`. Die offizielle Doku-Seite zu Runtimes ist ein Platzhalter.

## Engines und Formate

### RT-001 — Engines als getrennt versionierte Pakete
- **Priorität:** MUSS  ·  **Engine-Bezug:** neutral  ·  **Status:** Entwurf
- **Anforderung:** Das System MUSS Inference Engines als eigenständige Pakete führen, die unabhängig von der Anwendung installiert, aktualisiert und entfernt werden können.
- **Akzeptanzkriterien:**
  - AK1: WENN eine neue Engine-Version installiert wird, DANN ist kein Update und kein Neustart der Anwendung nötig.
  - AK2: WENN eine Engine-Version entfernt wird, DANN bleibt die Anwendung funktionsfähig, sofern eine andere Engine für das Format vorhanden ist.
  - AK3: GEGEBEN eine frische Installation, DANN ist mindestens eine zur Hardware passende Engine vorhanden oder wird beim ersten Start bezogen.
- **Quelle:** https://lmstudio.ai/blog/lmstudio-v0.3.0 · https://lmstudio.ai/docs/app/offline

### RT-002 — Unterstützte Modellformate und Modelltypen
- **Priorität:** MUSS  ·  **Engine-Bezug:** llama.cpp, MLX  ·  **Status:** Entwurf
- **Anforderung:** Das System MUSS Textmodelle, bildfähige Modelle und Embedding-Modelle in den Formaten der installierten Engines laden und ausführen.
- **Akzeptanzkriterien:**
  - AK1: GEGEBEN eine Engine für ein Format, WENN ein Modell dieses Formats geladen wird, DANN ist es für Chat bzw. Embeddings nutzbar.
  - AK2: FALLS für das Format eines Modells keine Engine installiert ist, DANN nennt die Fehlermeldung das Format und bietet die Installation einer passenden Engine an.
  - AK3: WENN die Modellinformation abgefragt wird, DANN nennt sie Format und Typ.
- **Details:** Referenz: GGUF über llama.cpp (alle Plattformen), MLX-Safetensors über MLX (Apple Silicon); seit 0.4.25 zusätzlich Splash (Apple Silicon ab M3). Typen: `llm`, `embedding`, `decision`. Bild- und Audioerzeugung sowie Reranker sind nicht belegt.
- **Quelle:** https://lmstudio.ai/docs/developer/rest/list · https://lmstudio.ai/blog/lmstudio-v0.3.4

### RT-003 — Standard-Engine je Modellformat
- **Priorität:** MUSS  ·  **Engine-Bezug:** neutral  ·  **Status:** Entwurf
- **Anforderung:** Das System MUSS je Modellformat genau eine installierte Engine-Version als Standard führen und diese Wahl änderbar machen.
- **Akzeptanzkriterien:**
  - AK1: WENN für ein Format eine andere Engine gewählt wird, DANN laden danach geladene Modelle dieses Formats mit der neuen Engine; bereits geladene bleiben unverändert.
  - AK2: WENN die Wahl per CLI geändert wird, DANN zeigt die GUI dieselbe Wahl.
- **Abhängigkeiten:** CLI-036, LOAD-025
- **Quelle:** UI-Texttabelle (developer.json) · https://lmstudio.ai/docs/cli/runtime

### RT-004 — Backend-Varianten
- **Priorität:** MUSS  ·  **Engine-Bezug:** llama.cpp  ·  **Status:** Entwurf
- **Anforderung:** Das System MUSS je Engine Varianten für die unterstützten Rechen-Backends anbieten und die zur Hardware passende automatisch wählen.
- **Akzeptanzkriterien:**
  - AK1: GEGEBEN eine NVIDIA-GPU mit ausreichend aktuellem Treiber, DANN wird eine CUDA-Variante gewählt.
  - AK2: GEGEBEN keine unterstützte GPU, DANN wird die CPU-Variante gewählt.
  - AK3: FALLS der Treiber für die neueste CUDA-Variante zu alt ist, DANN wird eine ältere kompatible Variante gewählt.
- **Details:** Referenz: CPU, CUDA 11/12/13, Vulkan, ROCm, Metal. CUDA 12 erfordert Treiber ≥ 551.61 (Windows) bzw. ≥ 550.54.14 (Linux).
- **Abhängigkeiten:** HW-001
- **Quelle:** https://lmstudio.ai/blog/lmstudio-v0.3.9 · https://lmstudio.ai/blog/lmstudio-v0.3.15

## Verwaltung

### RT-010 — Runtime-Übersicht
- **Priorität:** SOLL  ·  **Engine-Bezug:** neutral  ·  **Status:** Entwurf
- **Anforderung:** Die GUI MUSS installierte und verfügbare Engine-Pakete mit Version, Kompatibilität und Versionshinweisen auflisten.
- **Akzeptanzkriterien:**
  - AK1: WENN die Übersicht geöffnet wird, DANN zeigt sie je Paket Name, installierte Version und ob eine neuere verfügbar ist.
  - AK2: WENN der Filter „nur kompatible" aktiv ist, DANN erscheinen nur Pakete, die auf der Hardware lauffähig sind.
  - AK3: WENN die Versionsverwaltung eines Pakets geöffnet wird, DANN sind alle installierten Versionen, deren Versionshinweise und eine Deinstallation je Version verfügbar.
- **Quelle:** UI-Texttabelle (developer.json) · https://lmstudio.ai/blog/lmstudio-v0.3.10

### RT-011 — Automatische Aktualisierung der Engines
- **Priorität:** SOLL  ·  **Engine-Bezug:** neutral  ·  **Status:** Entwurf
- **Anforderung:** WO die automatische Aktualisierung aktiv ist, MUSS das System beim Start neuere Versionen der als Standard gewählten Engines beziehen.
- **Akzeptanzkriterien:**
  - AK1: GEGEBEN die Standardeinstellung (an), WENN beim Start eine neuere Version vorliegt, DANN wird sie installiert und der Benutzer mit Versionshinweisen informiert.
  - AK2: WENN die Einstellung aus ist, DANN wird nur auf die verfügbare Version hingewiesen.
  - AK3: Aktualisierungen erfolgen nicht, während ein Modell mit der betroffenen Engine generiert.
- **Quelle:** https://lmstudio.ai/blog/lmstudio-v0.3.9 · https://lmstudio.ai/blog/lmstudio-v0.3.10

### RT-012 — Aufräumen ungenutzter Engine-Pakete
- **Priorität:** KANN  ·  **Engine-Bezug:** neutral  ·  **Status:** Entwurf
- **Anforderung:** WO die Einstellung aktiv ist, MUSS das System am längsten unbenutzte Engine-Versionen und nicht mehr benötigte Abhängigkeiten selbsttätig entfernen.
- **Akzeptanzkriterien:**
  - AK1: WENN eine neue Version installiert wurde, DANN werden ältere, nicht als Standard gewählte Versionen entfernt.
  - AK2: WENN die Einstellung aus ist, DANN bleibt jede installierte Version erhalten.
- **Quelle:** https://lmstudio.ai/blog/lmstudio-v0.3.16 · https://lmstudio.ai/blog/lmstudio-v0.3.19

### RT-013 — Kompatibilitätsprüfung
- **Priorität:** MUSS  ·  **Engine-Bezug:** neutral  ·  **Status:** Entwurf
- **Anforderung:** Das System MUSS für jedes Engine-Paket prüfen, ob es auf der vorhandenen Hardware und mit den vorhandenen Systembibliotheken lauffähig ist, und das Ergebnis anzeigen.
- **Akzeptanzkriterien:**
  - AK1: GEGEBEN eine CPU ohne den geforderten Befehlssatz, DANN ist das Paket als „inkompatibel" gekennzeichnet.
  - AK2: FALLS Systembibliotheken fehlen, DANN zeigt das Paket den Status „fehlende Bibliotheken" und bietet eine Behebung an.
  - AK3: WENN die Prüfung manuell neu angestoßen wird, DANN wird der Status aktualisiert.
- **Details:** Alle Engines der Referenz verlangen auf x64 AVX2.
- **Quelle:** https://lmstudio.ai/blog/lmstudio-v0.3.6 · https://lmstudio.ai/blog/lmstudio-v0.3.8

### RT-014 — Release-Kanal für Engines
- **Priorität:** KANN  ·  **Engine-Bezug:** neutral  ·  **Status:** Entwurf
- **Anforderung:** Das System MUSS für Engine-Pakete zwischen stabilem und Vorab-Kanal wählen lassen, unabhängig vom Kanal der Anwendung.
- **Akzeptanzkriterien:**
  - AK1: GEGEBEN der Vorab-Kanal, WENN nach Aktualisierungen gesucht wird, DANN werden auch Vorabversionen angeboten.
- **Quelle:** UI-Texttabelle (settings.json)

### RT-015 — Engine als eigener Prozess
- **Priorität:** SOLL  ·  **Engine-Bezug:** neutral  ·  **Status:** Entwurf
- **Anforderung:** Das System MUSS Engines über eine definierte Schnittstelle als getrennte Prozesse ansteuern, sodass neue Engine-Versionen ohne Änderung der Anwendung eingebunden werden können.
- **Akzeptanzkriterien:**
  - AK1: WENN ein Modell geladen ist, DANN läuft die Inferenz in einem von der GUI getrennten Prozess.
  - AK2: FALLS der Engine-Prozess abstürzt, DANN bleibt die Anwendung bedienbar und meldet den Fehler an der betroffenen Instanz.
- **Details:** Referenz: „LM Studio Engine Protocol", stabil und Standard seit 0.4.19. AK2 ist aus der Architektur abgeleitet *(unbestätigt)*.
- **Quelle:** https://lmstudio.ai/changelog/lmstudio-v0.4.19

## Hardware

### HW-001 — Hardware-Erkennung
- **Priorität:** MUSS  ·  **Engine-Bezug:** neutral  ·  **Status:** Entwurf
- **Anforderung:** Das System MUSS CPU, unterstützte Befehlssätze, Arbeitsspeicher sowie alle GPUs mit Typ und Speichergröße erkennen.
- **Akzeptanzkriterien:**
  - AK1: WENN die Erkennung läuft, DANN liefert sie je GPU Name, Backend-Typ, dedizierten Speicher und ob sie integriert ist.
  - AK2: WENN die Hardware-Daten per CLI abgefragt werden, DANN stimmen sie mit der Anzeige der GUI überein.
  - AK3: Die Ergebnisse stehen der Speicherabschätzung, der Varianten-Einschätzung und der Engine-Wahl zur Verfügung.
- **Abhängigkeiten:** CLI-037
- **Quelle:** https://lmstudio.ai/blog/lmstudio-v0.3.7

### HW-002 — Hardware-Ansicht
- **Priorität:** SOLL  ·  **Engine-Bezug:** neutral  ·  **Status:** Entwurf
- **Anforderung:** Die GUI MUSS die erkannte Hardware und die GPU-Steuerung in einer eigenen Ansicht zeigen, die sich als separates Fenster ablösen lässt.
- **Akzeptanzkriterien:**
  - AK1: WENN die Ansicht geöffnet wird, DANN zeigt sie CPU mit Befehlssatz-Kompatibilität, Arbeitsspeicher und jede GPU mit Speicher.
  - AK2: SOLANGE Modelle geladen sind, zeigt die Ansicht die aktuelle Speicherauslastung.
  - AK3: WENN die Ansicht abgelöst wird, DANN bleibt sie neben dem Hauptfenster sichtbar.
- **Abhängigkeiten:** LOAD-011
- **Quelle:** https://lmstudio.ai/blog/lmstudio-v0.3.7 · https://lmstudio.ai/blog/lmstudio-v0.3.14

### HW-003 — Umgebungsvariablen für Engines
- **Priorität:** KANN  ·  **Engine-Bezug:** neutral  ·  **Status:** Entwurf
- **Anforderung:** Die GUI MUSS Umgebungsvariablen festlegen lassen, die an die Engine-Prozesse übergeben werden.
- **Akzeptanzkriterien:**
  - AK1: WENN eine Variable gesetzt ist, DANN ist sie im Prozess jeder danach gestarteten Engine vorhanden.
  - AK2: WENN „zurücksetzen" gewählt wird, DANN sind alle gesetzten Variablen entfernt.
- **Quelle:** UI-Texttabelle (config.json)
