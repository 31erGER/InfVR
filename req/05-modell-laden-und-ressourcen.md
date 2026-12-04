# 05 — Modelle laden und Ressourcen steuern

Präfix `LOAD`. Laden, Entladen und alle Parameter, die beim Laden festgelegt werden. Dieser Bereich ist am stärksten engine-gebunden; siehe *Engine-Bezug* je Anforderung und `00-kontext-und-glossar.md`.

Quellenbasis: Release Notes 0.3.0–0.4.29, UI-Texttabelle (`config.json`, `settings.json`), SDK-Konfigurationsschema <https://github.com/lmstudio-ai/lmstudio-js/blob/main/packages/lms-kv-config/src/schema.ts>, <https://lmstudio.ai/docs/app/advanced/parallel-requests>, <https://lmstudio.ai/docs/app/advanced/speculative-decoding>. Die offizielle Parameterreferenz der App ist ein Platzhalter; Wertebereiche und Defaults stammen aus dem SDK-Schema.

## Laden und Entladen

### LOAD-001 — Modell über den Modelllader laden
- **Priorität:** MUSS  ·  **Engine-Bezug:** neutral  ·  **Status:** Entwurf
- **Anforderung:** Die GUI MUSS von jedem Bereich aus einen Modelllader öffnen, der die lokalen Modelle auflistet und das gewählte Modell lädt.
- **Akzeptanzkriterien:**
  - AK1: WENN der Lader geöffnet wird, DANN sind alle lokalen Modelle aufgeführt, standardmäßig nach letzter Verwendung sortiert, und per Texteingabe filterbar.
  - AK2: WENN ein Modell gewählt wird, DANN wird es geladen, der Fortschritt angezeigt und es steht danach für Chat und API bereit.
  - AK3: FALLS das Laden fehlschlägt, DANN nennt die GUI die Ursache und der vorherige Zustand bleibt erhalten.
- **Quelle:** https://lmstudio.ai/docs/app/basics · https://lmstudio.ai/blog/lmstudio-v0.3.15

### LOAD-002 — Ladeparameter beim Laden festlegen
- **Priorität:** MUSS  ·  **Engine-Bezug:** neutral  ·  **Status:** Entwurf
- **Anforderung:** WO der Entwicklermodus aktiv ist, MUSS der Modelllader vor dem Laden alle für die Engine des Modells gültigen Ladeparameter zur Bearbeitung anbieten.
- **Akzeptanzkriterien:**
  - AK1: WENN „Parameter manuell wählen" aktiv ist, DANN erscheint vor dem Laden ein Dialog mit den Parametern, vorbelegt mit den Standardwerten des Modells.
  - AK2: WENN „erweiterte Einstellungen" eingeblendet wird, DANN erscheinen zusätzlich die selten benötigten Parameter.
  - AK3: WENN ein Parameter für die Engine des Modells nicht existiert, DANN wird er nicht angezeigt.
  - AK4: WENN ein Parameter zurückgesetzt wird, DANN gilt wieder der Standardwert.
- **Abhängigkeiten:** APP-003, MOD-020
- **Quelle:** https://lmstudio.ai/docs/app/advanced/per-model · https://lmstudio.ai/docs/app/advanced/parallel-requests

### LOAD-003 — Mehrere Modelle gleichzeitig
- **Priorität:** MUSS  ·  **Engine-Bezug:** neutral  ·  **Status:** Entwurf
- **Anforderung:** Das System MUSS mehrere Modelle gleichzeitig geladen halten können, auch solche unterschiedlicher Engines und unterschiedlichen Typs.
- **Akzeptanzkriterien:**
  - AK1: GEGEBEN ein geladenes LLM, WENN ein Embedding-Modell geladen wird, DANN sind beide gleichzeitig nutzbar.
  - AK2: GEGEBEN die Einstellung „vor dem Laden zuerst entladen", WENN im Chat ein anderes Modell gewählt wird, DANN wird das bisherige zuvor entladen.
  - AK3: WENN dasselbe Modell ein zweites Mal mit anderem Bezeichner geladen wird, DANN existieren zwei unabhängige Instanzen.
- **Quelle:** https://lmstudio.ai/blog/lmstudio-v0.3.0 · https://lmstudio.ai/blog/lmstudio-v0.3.4

### LOAD-004 — Modell entladen
- **Priorität:** MUSS  ·  **Engine-Bezug:** neutral  ·  **Status:** Entwurf
- **Anforderung:** Die GUI MUSS jede geladene Instanz einzeln entladen können.
- **Akzeptanzkriterien:**
  - AK1: WENN „Auswerfen" gewählt wird, DANN ist der von der Instanz belegte RAM und VRAM freigegeben und die Instanz in keiner Auswahl mehr als geladen geführt.
  - AK2: FALLS während des Entladens eine Generierung läuft, DANN endet sie mit dem Stoppgrund „Modell entladen".
- **Quelle:** UI-Texttabelle (chat.json)

### LOAD-005 — Parameter eines geladenen Modells ändern
- **Priorität:** SOLL  ·  **Engine-Bezug:** neutral  ·  **Status:** Entwurf
- **Anforderung:** WENN Ladeparameter einer geladenen Instanz geändert werden, MUSS die GUI das Neuladen mit den geänderten Werten anbieten.
- **Akzeptanzkriterien:**
  - AK1: WENN ein Ladeparameter geändert wird, DANN erscheint „Neu laden, um Änderungen anzuwenden".
  - AK2: WENN neu geladen wird, DANN gelten die neuen Werte und der Bezeichner der Instanz bleibt gleich.
- **Quelle:** https://lmstudio.ai/blog/0.4.0

### LOAD-006 — Bezeichner und Verweildauer beim Laden
- **Priorität:** SOLL  ·  **Engine-Bezug:** neutral  ·  **Status:** Entwurf
- **Anforderung:** Der Modelllader MUSS beim Laden einen frei wählbaren API-Bezeichner und eine Leerlaufzeit bis zum automatischen Entladen annehmen.
- **Akzeptanzkriterien:**
  - AK1: WENN ein Bezeichner angegeben wird, DANN ist die Instanz in allen APIs unter diesem Namen ansprechbar.
  - AK2: WENN eine Leerlaufzeit in Minuten angegeben wird, DANN wird die Instanz nach dieser Zeit ohne Anfrage entladen.
  - AK3: WENN keine Leerlaufzeit angegeben wird, DANN bleibt eine manuell geladene Instanz unbegrenzt geladen.
- **Abhängigkeiten:** SRV-020
- **Quelle:** https://lmstudio.ai/docs/developer/core/ttl-and-auto-evict · UI-Texttabelle (config.json)

### LOAD-007 — Kontextlänge
- **Priorität:** MUSS  ·  **Engine-Bezug:** neutral  ·  **Status:** Entwurf
- **Anforderung:** Das System MUSS die Kontextlänge je Ladevorgang einstellbar machen, begrenzt durch das vom Modell unterstützte Maximum.
- **Akzeptanzkriterien:**
  - AK1: WENN der Lader angezeigt wird, DANN nennt er das vom Modell unterstützte Maximum und bietet an, es mit einem Klick zu übernehmen.
  - AK2: FALLS ein Wert über dem Maximum eingegeben wird, DANN wird er abgelehnt oder auf das Maximum begrenzt.
  - AK3: WENN kein Wert gesetzt ist, DANN gilt die globale Standard-Kontextlänge aus den Einstellungen.
- **Details:** Globaler Standard 8 192 Tokens seit 0.4.16 (zuvor 4 096); globale Einstellung seit 0.3.24.
- **Quelle:** https://lmstudio.ai/blog/lmstudio-v0.3.24 · https://lmstudio.ai/changelog/lmstudio-v0.4.16

### LOAD-008 — Automatische Anpassung an die Hardware
- **Priorität:** SOLL  ·  **Engine-Bezug:** neutral  ·  **Status:** Entwurf
- **Anforderung:** WENN ein Modell ohne manuelle Parameter geladen wird, MUSS das System GPU-Nutzung und Kontextlänge so wählen, dass das Modell in den verfügbaren Speicher passt.
- **Akzeptanzkriterien:**
  - AK1: GEGEBEN ein Modell, das vollständig in den GPU-Speicher passt, WENN es automatisch geladen wird, DANN liegt es vollständig auf der GPU.
  - AK2: GEGEBEN ein Modell, das nur teilweise passt, DANN wird nur so viel ausgelagert, dass der GPU-Speicher nicht überläuft.
  - AK3: WENN die automatische Kontextanpassung greift, DANN wird eine einstellbare Mindest-Kontextlänge nicht unterschritten.
- **Quelle:** https://lmstudio.ai/blog/lmstudio-v0.3.0 · SDK-Schema (`autoFit`)

## GPU und Speicher

### LOAD-010 — GPU-Auslagerung
- **Priorität:** MUSS  ·  **Engine-Bezug:** llama.cpp  ·  **Status:** Entwurf
- **Anforderung:** Das System MUSS je Ladevorgang einstellbar machen, welcher Anteil des Modells auf die GPU ausgelagert wird.
- **Akzeptanzkriterien:**
  - AK1: WENN der Regler auf „Aus" steht, DANN läuft das Modell vollständig auf der CPU.
  - AK2: WENN der Regler auf „Max" steht, DANN liegen alle Schichten auf der GPU.
  - AK3: WENN ein Zwischenwert gewählt wird, DANN liegt die entsprechende Zahl von Schichten auf der GPU und die Speicherschätzung aktualisiert sich.
- **Details:** GUI in Schichten; CLI/SDK als Anteil 0–1, `off`, `max`.
- **Quelle:** https://lmstudio.ai/docs/cli/local-models/load · SDK-Schema

### LOAD-011 — GPUs einzeln aktivieren und deaktivieren
- **Priorität:** SOLL  ·  **Engine-Bezug:** neutral  ·  **Status:** Entwurf
- **Anforderung:** WO mehrere GPUs vorhanden sind, MUSS die GUI jede GPU einzeln für die Modellnutzung ein- und ausschalten lassen.
- **Akzeptanzkriterien:**
  - AK1: WENN eine GPU deaktiviert ist, DANN belegt ein danach geladenes Modell auf ihr keinen Speicher.
  - AK2: WENN alle GPUs deaktiviert sind, DANN laden Modelle auf der CPU.
  - AK3: WENN die Einstellung geändert wird, DANN bleiben bereits geladene Modelle unverändert.
  - AK4: GEGEBEN eine integrierte GPU neben einer dedizierten, DANN ist die integrierte standardmäßig deaktiviert.
- **Abhängigkeiten:** HW-001
- **Quelle:** https://lmstudio.ai/blog/lmstudio-v0.3.14 · https://lmstudio.ai/changelog/lmstudio-v0.4.17

### LOAD-012 — Verteilungsstrategie über mehrere GPUs
- **Priorität:** SOLL  ·  **Engine-Bezug:** llama.cpp  ·  **Status:** Entwurf
- **Anforderung:** WO mehrere GPUs aktiv sind, MUSS die GUI wählen lassen, wie ein Modell auf sie verteilt wird.
- **Akzeptanzkriterien:**
  - AK1: GEGEBEN „gleichmäßig", DANN wird das Modell zu etwa gleichen Teilen auf die aktiven GPUs verteilt.
  - AK2: GEGEBEN „Prioritätsreihenfolge", DANN wird die erste GPU gefüllt, bevor die nächste verwendet wird; die Reihenfolge ist per Drag-and-drop änderbar.
  - AK3: GEGEBEN „benutzerdefiniert", DANN wird je GPU höchstens die eingestellte Speichermenge belegt.
- **Details:** Prioritätsreihenfolge bei Einführung nur CUDA. SDK-Strategien: `evenly`, `priorityOrder`, `tensor`, `custom`.
- **Quelle:** https://lmstudio.ai/blog/lmstudio-v0.3.14

### LOAD-013 — Auslagerung auf dedizierten GPU-Speicher begrenzen
- **Priorität:** SOLL  ·  **Engine-Bezug:** llama.cpp  ·  **Status:** Entwurf
- **Anforderung:** WO die Option aktiv ist, MUSS das System Modellgewichte nur in dedizierten GPU-Speicher und RAM legen und die Auslagerung selbsttätig reduzieren, statt gemeinsam genutzten GPU-Speicher zu belegen.
- **Akzeptanzkriterien:**
  - AK1: GEGEBEN ein Modell, das größer als der dedizierte VRAM ist, WENN es mit aktiver Option geladen wird, DANN bleibt die Belegung des gemeinsam genutzten GPU-Speichers durch Gewichte bei null.
- **Details:** Bei Einführung nur CUDA.
- **Quelle:** https://lmstudio.ai/blog/lmstudio-v0.3.14

### LOAD-014 — Tensor-Parallelität über mehrere GPUs
- **Priorität:** KANN  ·  **Engine-Bezug:** llama.cpp  ·  **Status:** Entwurf
- **Anforderung:** WO mehrere gleichartige GPUs vorhanden sind, MUSS das System ein Modell mit Tensor-Parallelität über diese GPUs ausführen können.
- **Akzeptanzkriterien:**
  - AK1: WENN die Strategie „Tensor" gewählt ist, DANN rechnen alle beteiligten GPUs während der Generierung gleichzeitig.
- **Details:** CUDA, seit 0.4.15.
- **Quelle:** https://lmstudio.ai/changelog/lmstudio-v0.4.15

### LOAD-015 — Speicherverhalten beim Laden
- **Priorität:** KANN  ·  **Engine-Bezug:** llama.cpp  ·  **Status:** Entwurf
- **Anforderung:** Das System MUSS einstellbar machen, ob das Modell im Arbeitsspeicher fixiert, per Memory-Mapping oder per Direct I/O geladen wird.
- **Akzeptanzkriterien:**
  - AK1: GEGEBEN „im Speicher halten" aktiv, DANN wird das Modell vom Betriebssystem nicht ausgelagert.
  - AK2: GEGEBEN „mmap" inaktiv, DANN wird das Modell vollständig in den Prozessspeicher gelesen.
- **Details:** Defaults: Halten an, mmap an, Direct I/O aus.
- **Quelle:** SDK-Schema · https://lmstudio.ai/changelog/lmstudio-v0.4.21

### LOAD-016 — Rechen- und Batch-Parameter
- **Priorität:** KANN  ·  **Engine-Bezug:** llama.cpp  ·  **Status:** Entwurf
- **Anforderung:** Das System MUSS die Zahl der CPU-Threads sowie logische und physische Batchgröße je Ladevorgang einstellbar machen.
- **Akzeptanzkriterien:**
  - AK1: WENN die Thread-Zahl gesetzt ist, DANN nutzt die Engine höchstens so viele Threads für die Berechnung.
  - AK2: WENN die Batchgrößen geändert werden, DANN aktualisiert sich die Speicherschätzung.
- **Details:** Defaults: Threads 4, Evaluation Batch Size 2048, Physical Batch Size 512 (seit 0.4.15). CPU-Threads seit 0.4.17 Ladeparameter.
- **Quelle:** SDK-Schema · https://lmstudio.ai/changelog/lmstudio-v0.4.17

### LOAD-017 — Flash Attention
- **Priorität:** KANN  ·  **Engine-Bezug:** llama.cpp  ·  **Status:** Entwurf
- **Anforderung:** Das System MUSS Flash Attention je Ladevorgang ein- und ausschaltbar machen.
- **Akzeptanzkriterien:**
  - AK1: GEGEBEN ein GPU-Backend, WENN ohne manuelle Angabe geladen wird, DANN ist Flash Attention aktiv.
  - AK2: WENN die Option geändert wird, DANN aktualisiert sich die Speicherschätzung.
- **Details:** Standardmäßig an für CUDA (0.3.31), Vulkan und Metal (0.3.32).
- **Quelle:** https://lmstudio.ai/blog/lmstudio-v0.3.31 · https://lmstudio.ai/blog/lmstudio-v0.3.32

### LOAD-018 — Quantisierung des KV-Cache
- **Priorität:** KANN  ·  **Engine-Bezug:** llama.cpp, MLX  ·  **Status:** Entwurf
- **Anforderung:** Das System MUSS den KV-Cache in reduzierter Genauigkeit halten können, um Speicher zu sparen.
- **Akzeptanzkriterien:**
  - AK1: WENN eine Quantisierungsstufe gewählt wird, DANN sinkt der geschätzte Speicherbedarf des Kontexts.
  - AK2: FALLS unter llama.cpp die V-Cache-Quantisierung ohne Flash Attention gewählt wird, DANN weist die GUI auf die Abhängigkeit hin.
- **Details:** llama.cpp: K und V getrennt, Typen `f32, f16, q8_0, q4_0, q4_1, iq4_nl, q5_0, q5_1`. MLX: Bits 8/6/4/3/2, Gruppengröße 32/64/128, Startlänge (Default 5000 Tokens). Als experimentell gekennzeichnet.
- **Quelle:** https://lmstudio.ai/blog/lmstudio-v0.3.7 · https://lmstudio.ai/blog/lmstudio-v0.3.9

### LOAD-019 — Optionen für Mixture-of-Experts-Modelle
- **Priorität:** KANN  ·  **Engine-Bezug:** llama.cpp  ·  **Status:** Entwurf
- **Anforderung:** WO ein Modell eine Mixture-of-Experts-Architektur hat, MUSS das System einstellbar machen, für wie viele Schichten die Expertengewichte auf der CPU verbleiben.
- **Akzeptanzkriterien:**
  - AK1: WENN der Regler erhöht wird, DANN sinkt der geschätzte GPU-Speicherbedarf.
  - AK2: GEGEBEN ein Modell ohne diese Architektur, DANN wird der Regler nicht angezeigt.
- **Quelle:** https://lmstudio.ai/blog/lmstudio-v0.3.23 · https://lmstudio.ai/blog/0.4.0

### LOAD-020 — Speicherabschätzung vor dem Laden
- **Priorität:** MUSS  ·  **Engine-Bezug:** neutral  ·  **Status:** Entwurf
- **Anforderung:** Der Modelllader MUSS den voraussichtlichen GPU- und Gesamtspeicherbedarf der gewählten Konfiguration anzeigen und bei jeder Parameteränderung aktualisieren.
- **Akzeptanzkriterien:**
  - AK1: WENN die Kontextlänge oder die GPU-Auslagerung geändert wird, DANN aktualisiert sich die Schätzung ohne Ladevorgang.
  - AK2: WENN das Modell einen Bildadapter hat, DANN ist dessen Bedarf in der Schätzung enthalten.
  - AK3: WENN geladen wurde, DANN weicht der tatsächliche Bedarf um höchstens einen in der Spec festzulegenden Prozentsatz von der Schätzung ab.
- **Quelle:** https://lmstudio.ai/blog/lmstudio-v0.3.27 · https://lmstudio.ai/blog/lmstudio-v0.3.28

### LOAD-021 — Speicherschutz beim Laden
- **Priorität:** MUSS  ·  **Engine-Bezug:** neutral  ·  **Status:** Entwurf
- **Anforderung:** FALLS der geschätzte Speicherbedarf die eingestellte Schutzgrenze überschreitet, MUSS das System das Laden verweigern und die Ursache nennen.
- **Akzeptanzkriterien:**
  - AK1: GEGEBEN eine aktive Schutzstufe, WENN ein zu großes Modell geladen werden soll, DANN wird nicht geladen und die Meldung nennt den geschätzten Bedarf und verlinkt die Schutzeinstellung.
  - AK2: WENN die Schutzstufe geändert wird, DANN gilt die neue Grenze ab dem nächsten Ladeversuch.
  - AK3: GEGEBEN ein bedarfsgesteuerter Ladeversuch über die API, FALLS der Schutz greift, DANN erhält der Aufrufer einen Fehler und der Vorfall steht im Serverlog.
- **Details:** Stufen laut UI-Texttabelle: Aus, Locker, Ausgewogen, Streng, Benutzerdefiniert (Grenze in GB). Standardstufe und Schwellen *(unbestätigt)*.
- **Quelle:** UI-Texttabelle (settings.json) · https://lmstudio.ai/blog/lmstudio-v0.3.31

### LOAD-022 — Speicherschutz übergehen
- **Priorität:** SOLL  ·  **Engine-Bezug:** neutral  ·  **Status:** Entwurf
- **Anforderung:** WENN der Speicherschutz ein Laden verweigert, MUSS die GUI dem Benutzer eine bewusste Übersteuerung für diesen Ladevorgang anbieten.
- **Akzeptanzkriterien:**
  - AK1: WENN „trotzdem laden" mit gehaltener Zusatztaste gewählt wird, DANN wird der Ladevorgang ohne Schutzprüfung ausgeführt.
  - AK2: GEGEBEN die Einstellung „trotzdem laden ohne Zusatztaste erlauben", DANN genügt ein einfacher Klick.
- **Quelle:** UI-Texttabelle (settings.json) · https://lmstudio.ai/blog/lmstudio-v0.3.27

### LOAD-023 — Reproduzierbarkeit über Seed
- **Priorität:** SOLL  ·  **Engine-Bezug:** neutral  ·  **Status:** Entwurf
- **Anforderung:** Das System MUSS einen festen Seed für die Zufallszahlen der Generierung einstellbar machen.
- **Akzeptanzkriterien:**
  - AK1: GEGEBEN ein fester Seed und identische Parameter, WENN derselbe Prompt zweimal generiert wird, DANN sind die Ausgaben identisch.
  - AK2: WENN kein Seed gesetzt ist, DANN wird je Generierung ein zufälliger verwendet.
- **Quelle:** SDK-Schema · UI-Texttabelle (config.json)

### LOAD-024 — Rohargumente der Engine
- **Priorität:** KANN  ·  **Engine-Bezug:** llama.cpp  ·  **Status:** Entwurf
- **Anforderung:** WO der Entwicklermodus aktiv ist, MUSS das System beim Laden zusätzliche Argumente und Umgebungsvariablen unverändert an die Engine durchreichen können.
- **Akzeptanzkriterien:**
  - AK1: WENN ein Schlüssel-Wert-Paar eingetragen ist, DANN wird es beim Start der Engine übergeben und überschreibt den vom System gesetzten Wert.
  - AK2: FALLS die Engine ein Argument ablehnt, DANN schlägt das Laden mit der Meldung der Engine fehl.
- **Details:** Seit 0.4.24.
- **Quelle:** https://lmstudio.ai/changelog/lmstudio-v0.4.24

### LOAD-025 — Engine und Engine-Version je Modell
- **Priorität:** KANN  ·  **Engine-Bezug:** neutral  ·  **Status:** Entwurf
- **Anforderung:** Das System MUSS je Modell festlegen lassen, mit welcher installierten Engine und Engine-Version es geladen wird.
- **Akzeptanzkriterien:**
  - AK1: GEGEBEN eine Festlegung für ein Modell, WENN es geladen wird, DANN wird diese Engine-Version verwendet, auch wenn für das Format eine andere als Standard gewählt ist.
  - AK2: FALLS die festgelegte Version nicht installiert ist, DANN schlägt das Laden mit entsprechendem Hinweis fehl.
- **Details:** Seit 0.4.29.
- **Abhängigkeiten:** RT-003
- **Quelle:** https://lmstudio.ai/changelog/lmstudio-v0.4.29

## Spekulatives Dekodieren

### LOAD-030 — Draft-Modell zuordnen
- **Priorität:** KANN  ·  **Engine-Bezug:** llama.cpp, MLX  ·  **Status:** Entwurf
- **Anforderung:** Das System MUSS einem Hauptmodell ein kleineres Draft-Modell zuordnen können, dessen Vorschläge vom Hauptmodell geprüft werden, ohne die Ausgabe zu verändern.
- **Akzeptanzkriterien:**
  - AK1: GEGEBEN ein fester Seed und Temperatur 0, WENN mit und ohne Draft-Modell generiert wird, DANN sind die Ausgaben identisch.
  - AK2: WENN ein Draft-Modell zugeordnet ist, DANN wird es zusammen mit dem Hauptmodell geladen und vollständig auf die GPU gelegt.
  - AK3: WENN eine Generierung endet, DANN weisen die Statistiken akzeptierte und gesamte Draft-Tokens aus.
- **Details:** Zuordnung als Modellstandard, im Lader, per API-Feld `draft_model` oder SDK-Feld `draftModel`.
- **Quelle:** https://lmstudio.ai/docs/app/advanced/speculative-decoding · https://lmstudio.ai/blog/lmstudio-v0.3.10

### LOAD-031 — Kompatibilitätsprüfung für Draft-Modelle
- **Priorität:** KANN  ·  **Engine-Bezug:** llama.cpp, MLX  ·  **Status:** Entwurf
- **Anforderung:** Die GUI MUSS in der Draft-Auswahl nur Modelle anbieten, die mit dem Hauptmodell kompatibel sind.
- **Akzeptanzkriterien:**
  - AK1: WENN die Auswahl geöffnet wird, DANN enthält sie nur Modelle derselben Engine mit übereinstimmendem Vokabular.
  - AK2: GEGEBEN kein kompatibles Modell, DANN zeigt die Auswahl einen entsprechenden Hinweis.
- **Quelle:** https://lmstudio.ai/docs/app/advanced/speculative-decoding

### LOAD-032 — Stellgrößen des spekulativen Dekodierens
- **Priorität:** KANN  ·  **Engine-Bezug:** llama.cpp, MLX  ·  **Status:** Entwurf
- **Anforderung:** Das System MUSS die Zahl der vorgeschlagenen Tokens und die Abbruchwahrscheinlichkeit des Draftings einstellbar machen.
- **Akzeptanzkriterien:**
  - AK1: WENN die maximale Draft-Länge geändert wird, DANN schlägt das Draft-Modell je Schritt höchstens so viele Tokens vor.
- **Details:** llama.cpp: Abbruchwahrscheinlichkeit 0–1 (0,75), minimale Länge 0–10 (0), maximale Länge 10–30 (16). MLX: Draft-Tokens 1–10 (2).
- **Quelle:** https://lmstudio.ai/blog/lmstudio-v0.3.11 · SDK-Schema

### LOAD-033 — Visualisierung akzeptierter Draft-Tokens
- **Priorität:** KANN  ·  **Engine-Bezug:** llama.cpp, MLX  ·  **Status:** Entwurf
- **Anforderung:** Die GUI MUSS auf Wunsch die vom Draft-Modell stammenden, akzeptierten Tokens in der Antwort farblich hervorheben.
- **Akzeptanzkriterien:**
  - AK1: WENN die Visualisierung aktiv ist, DANN sind akzeptierte Draft-Tokens von regulär erzeugten unterscheidbar.
- **Quelle:** https://lmstudio.ai/blog/lmstudio-v0.3.10

### LOAD-034 — Eingebaute Drafter
- **Priorität:** KANN  ·  **Engine-Bezug:** llama.cpp  ·  **Status:** Entwurf
- **Anforderung:** WO ein Modell eigene Vorhersageköpfe für mehrere Tokens mitbringt, MUSS das System diese statt eines separaten Draft-Modells verwenden können.
- **Akzeptanzkriterien:**
  - AK1: GEGEBEN ein Modell mit solchen Köpfen, WENN die Option aktiv ist, DANN weist die Statistik Draft-Tokens aus, ohne dass ein zweites Modell geladen ist.
- **Details:** MTP seit 0.4.14, DFlash/DSpark seit 0.4.22.
- **Quelle:** https://lmstudio.ai/changelog/lmstudio-v0.4.14 · https://lmstudio.ai/changelog/lmstudio-v0.4.22

## Parallelität und Cache

### LOAD-040 — Maximale gleichzeitige Vorhersagen je Instanz
- **Priorität:** MUSS  ·  **Engine-Bezug:** neutral  ·  **Status:** Entwurf
- **Anforderung:** Das System MUSS je Instanz einstellbar machen, wie viele Vorhersagen gleichzeitig verarbeitet werden.
- **Akzeptanzkriterien:**
  - AK1: WENN der Wert n gesetzt ist, DANN verarbeitet die Instanz bis zu n Anfragen gleichzeitig und reiht weitere ein.
  - AK2: WENN kein Wert gesetzt ist, DANN gilt 4.
- **Details:** Bereich 1–1023. llama.cpp ab Engine 2.0.0 (0.4.0), MLX Text ab 0.4.2, MLX Bild ab 0.4.13.
- **Abhängigkeiten:** SRV-030
- **Quelle:** https://lmstudio.ai/docs/app/advanced/parallel-requests · https://lmstudio.ai/blog/0.4.0

### LOAD-041 — Gemeinsamer KV-Cache für parallele Vorhersagen
- **Priorität:** KANN  ·  **Engine-Bezug:** llama.cpp  ·  **Status:** Entwurf
- **Anforderung:** WO parallele Vorhersagen aktiv sind, MUSS das System den Kontextspeicher von allen parallelen Vorhersagen gemeinsam nutzen lassen, statt ihn fest aufzuteilen.
- **Akzeptanzkriterien:**
  - AK1: GEGEBEN vier parallele Plätze und gemeinsamer Cache, WENN nur eine Anfrage läuft, DANN kann sie die volle Kontextlänge nutzen.
  - AK2: WENN die Zahl paralleler Plätze erhöht wird, DANN steigt der geschätzte Speicherbedarf nicht.
- **Details:** Default an.
- **Quelle:** https://lmstudio.ai/blog/0.4.0

### LOAD-042 — Wiederverwendung verarbeiteter Prompts
- **Priorität:** MUSS  ·  **Engine-Bezug:** neutral  ·  **Status:** Entwurf
- **Anforderung:** WENN eine Anfrage mit demselben Präfix beginnt wie eine vorherige Anfrage an dieselbe Instanz, MUSS das System die bereits berechneten Zustände wiederverwenden.
- **Akzeptanzkriterien:**
  - AK1: GEGEBEN ein Chat mit langem Verlauf, WENN eine Folgenachricht gesendet wird, DANN wird nur der neue Teil verarbeitet und die Zeit bis zum ersten Token ist deutlich kürzer als bei der ersten Anfrage.
  - AK2: WENN die API Nutzungsdaten liefert, DANN weisen sie die Zahl der aus dem Cache bedienten Tokens aus.
- **Details:** llama.cpp: Kontext-Checkpoints je Platz (Default 32). MLX: plattengestützter Cache (seit mlx-engine 1.8.5).
- **Quelle:** https://lmstudio.ai/blog/lmstudio-v0.3.4 · https://lmstudio.ai/blog/mlx-engine-agentic-workloads
