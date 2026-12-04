# 03 — Modellsuche und Download

Präfix `DISC`. Finden und Beziehen von Modellen aus Online-Quellen in der GUI. Download über CLI, SDK und REST siehe CLI-014, SDK-057, API-030.

Quellenbasis: <https://lmstudio.ai/docs/app/basics/download-model>, Release Notes, UI-Texttabelle (`discover.json`, `download.json`).

### DISC-001 — Modellsuche
- **Priorität:** MUSS  ·  **Engine-Bezug:** neutral  ·  **Status:** Entwurf
- **Anforderung:** Die GUI MUSS Modelle in einem Online-Katalog per Stichwort, per `publisher/modell` oder per vollständiger Repository-URL suchen.
- **Akzeptanzkriterien:**
  - AK1: WENN ein Stichwort eingegeben wird, DANN erscheinen Treffer ohne Bestätigen mit Enter.
  - AK2: WENN eine vollständige Hugging-Face-URL eingegeben wird, DANN wird genau dieses Repository angezeigt.
  - AK3: FALLS keine Netzverbindung besteht, DANN meldet die GUI dies verständlich und bleibt bedienbar.
- **Details:** Quelle der Referenz: Hugging Face plus kuratierter Katalog des Herstellers.
- **Quelle:** https://lmstudio.ai/docs/app/basics/download-model

### DISC-002 — Filtern und Sortieren der Treffer
- **Priorität:** SOLL  ·  **Engine-Bezug:** neutral  ·  **Status:** Entwurf
- **Anforderung:** Die GUI MUSS Suchtreffer nach Modellformat und Hardware-Passung filtern und nach Relevanz, Beliebtheit und Aktualität sortieren.
- **Akzeptanzkriterien:**
  - AK1: WENN ein Formatfilter gesetzt ist, DANN zeigen die Treffer nur Modelle dieses Formats; der Filter bleibt über Sitzungen erhalten.
  - AK2: WENN „passt auf dieses Gerät" gesetzt ist, DANN entfallen Modelle, deren kleinste Variante den verfügbaren Speicher übersteigt.
  - AK3: WENN eine Sortierung gewählt wird, DANN ordnen sich die Treffer entsprechend.
- **Details:** Sortierungen: Beste Übereinstimmung, meiste Likes, meiste Downloads, zuletzt aktualisiert, zuletzt erstellt.
- **Quelle:** https://lmstudio.ai/changelog/lmstudio-v0.4.29 · UI-Texttabelle (discover.json)

### DISC-003 — Kuratierte Empfehlungen
- **Priorität:** SOLL  ·  **Engine-Bezug:** neutral  ·  **Status:** Entwurf
- **Anforderung:** WENN die Modellsuche ohne Suchbegriff geöffnet wird, MUSS die GUI eine kuratierte Auswahl empfohlener Modelle zeigen, die auf die Hardware des Geräts passen.
- **Akzeptanzkriterien:**
  - AK1: WENN die Suche leer ist, DANN erscheinen Empfehlungen statt einer leeren Liste.
  - AK2: GEGEBEN die Standardeinstellung, DANN enthalten die Empfehlungen nur Modelle, die auf dem Gerät voraussichtlich lauffähig sind.
  - AK3: WENN ein empfohlenes Modell in mehreren Formaten vorliegt, DANN erscheint es als ein Eintrag.
- **Quelle:** https://lmstudio.ai/blog/lmstudio-v0.3.16 · https://lmstudio.ai/changelog/lmstudio-v0.3.21

### DISC-004 — Modelldetails
- **Priorität:** SOLL  ·  **Engine-Bezug:** neutral  ·  **Status:** Entwurf
- **Anforderung:** WENN ein Treffer gewählt wird, MUSS die GUI Beschreibung, Fähigkeiten, Parameterzahl, Architektur, Mindestspeicher und die verfügbaren Downloadoptionen anzeigen.
- **Akzeptanzkriterien:**
  - AK1: WENN ein Modell gewählt wird, DANN sind die Kennzeichen Bildeingabe, Tool-Nutzung und Reasoning sichtbar, sofern zutreffend.
  - AK2: WENN die Modellbeschreibung (README) vorhanden ist, DANN wird sie formatiert angezeigt.
- **Quelle:** https://lmstudio.ai/models

### DISC-005 — Variantenwahl mit Hardware-Einschätzung
- **Priorität:** MUSS  ·  **Engine-Bezug:** neutral  ·  **Status:** Entwurf
- **Anforderung:** Die GUI MUSS je Downloadoption Größe und eine Einschätzung anzeigen, ob die Variante auf der erkannten Hardware lauffähig ist.
- **Akzeptanzkriterien:**
  - AK1: WENN die Optionen angezeigt werden, DANN trägt jede eine der Einstufungen „vollständig auf GPU", „teilweise auf GPU", „passt voraussichtlich" oder „voraussichtlich zu groß".
  - AK2: WENN mehrere Optionen passen, DANN ist genau eine als „empfohlen" markiert.
  - AK3: WENN eine Option bereits heruntergeladen ist oder gerade lädt, DANN ist dies an der Option erkennbar.
- **Details:** In der Referenz sind Varianten Quantisierungsstufen (z. B. Q4_K_M, Q8_0; MLX 3–8 Bit).
- **Abhängigkeiten:** HW-001
- **Quelle:** UI-Texttabelle (discover.json) · https://lmstudio.ai/docs/app/basics/download-model

### DISC-006 — Download in das Modellverzeichnis
- **Priorität:** MUSS  ·  **Engine-Bezug:** neutral  ·  **Status:** Entwurf
- **Anforderung:** WENN eine Downloadoption gewählt wird, MUSS die Anwendung die Modelldateien in das Modellverzeichnis herunterladen und das Modell danach ohne Neustart nutzbar machen.
- **Akzeptanzkriterien:**
  - AK1: WENN der Download abgeschlossen ist, DANN erscheint das Modell in der Liste lokaler Modelle und im Modelllader.
  - AK2: WENN später eine weitere Variante desselben Modells geladen wird, DANN wird sie unter demselben Modell einsortiert.
  - AK3: WENN das Modell in Unterordnern des Quell-Repositories liegt, DANN wird es dennoch korrekt bezogen.
- **Abhängigkeiten:** MOD-010
- **Quelle:** https://lmstudio.ai/docs/app/basics/download-model · https://lmstudio.ai/blog/lmstudio-v0.3.9

### DISC-007 — Download-Übersicht
- **Priorität:** MUSS  ·  **Engine-Bezug:** neutral  ·  **Status:** Entwurf
- **Anforderung:** Die GUI MUSS laufende und abgeschlossene Downloads mit Fortschritt in einer eigenen Übersicht zeigen.
- **Akzeptanzkriterien:**
  - AK1: SOLANGE ein Download läuft, zeigt die Übersicht Prozent, übertragene Bytes und Geschwindigkeit; die Navigation zeigt die Zahl laufender Downloads.
  - AK2: WENN ein Download abgeschlossen ist, DANN bietet der Eintrag „Modell laden" und „im Dateimanager zeigen".
  - AK3: WENN die Übersicht als eigenes Fenster abgelöst wird, DANN bleibt sie beim Wechsel der Bereiche sichtbar.
- **Quelle:** UI-Texttabelle (download.json) · https://lmstudio.ai/blog/lmstudio-v0.3.17

### DISC-008 — Download abbrechen
- **Priorität:** MUSS  ·  **Engine-Bezug:** neutral  ·  **Status:** Entwurf
- **Anforderung:** Die GUI MUSS einen laufenden Download abbrechen können.
- **Akzeptanzkriterien:**
  - AK1: WENN ein Download abgebrochen wird, DANN werden die unvollständigen Dateien und leer gewordene Ordner entfernt.
- **Quelle:** https://lmstudio.ai/blog/0.4.0

### DISC-009 — Automatische Wiederholung
- **Priorität:** SOLL  ·  **Engine-Bezug:** neutral  ·  **Status:** Entwurf
- **Anforderung:** FALLS ein Download durch einen Netzwerkfehler unterbrochen wird, MUSS die Anwendung ihn selbsttätig mit wachsendem Abstand erneut versuchen.
- **Akzeptanzkriterien:**
  - AK1: GEGEBEN ein laufender Download, WENN die Verbindung kurz abbricht und wiederkehrt, DANN setzt der Download ohne Benutzereingriff fort.
  - AK2: FALLS alle Versuche scheitern, DANN wird der Download als fehlgeschlagen mit Ursache angezeigt.
- **Quelle:** https://lmstudio.ai/changelog/lmstudio-v0.4.3

### DISC-010 — Download per Deeplink
- **Priorität:** KANN  ·  **Engine-Bezug:** neutral  ·  **Status:** Entwurf
- **Anforderung:** WENN ein Download-Deeplink geöffnet wird, MUSS die GUI einen Dialog mit der empfohlenen und allen weiteren Downloadoptionen des benannten Modells zeigen.
- **Akzeptanzkriterien:**
  - AK1: WENN das Modell bereits lokal vorhanden ist, DANN bietet der Dialog stattdessen an, es in einem neuen Chat zu laden.
  - AK2: WENN „Download-Link kopieren" an einem Modell gewählt wird, DANN liegt ein solcher Deeplink in der Zwischenablage.
- **Abhängigkeiten:** APP-013
- **Quelle:** UI-Texttabelle (download.json)

### DISC-011 — Proxy für die Modellquelle
- **Priorität:** KANN  ·  **Engine-Bezug:** neutral  ·  **Status:** Entwurf
- **Anforderung:** WO die Modellquelle nicht direkt erreichbar ist, MUSS die Anwendung Suche und Download über einen einstellbaren Proxy leiten können.
- **Akzeptanzkriterien:**
  - AK1: GEGEBEN die aktivierte Proxy-Einstellung, WENN gesucht oder heruntergeladen wird, DANN gehen die Anfragen an den Proxy statt direkt an die Quelle.
- **Quelle:** https://lmstudio.ai/blog/lmstudio-v0.3.9

### DISC-012 — Katalog ohne Netz
- **Priorität:** KANN  ·  **Engine-Bezug:** neutral  ·  **Status:** Entwurf
- **Anforderung:** SOLANGE keine Netzverbindung besteht, MUSS die GUI einen mit der Anwendung ausgelieferten Stand des kuratierten Katalogs anzeigen.
- **Akzeptanzkriterien:**
  - AK1: GEGEBEN kein Netz, WENN die Modellsuche geöffnet wird, DANN sind die kuratierten Einträge sichtbar, Downloadoptionen jedoch als nicht verfügbar gekennzeichnet.
- **Quelle:** https://lmstudio.ai/docs/app/offline

### DISC-013 — Download pausieren und fortsetzen
- **Priorität:** KANN  ·  **Engine-Bezug:** neutral  ·  **Status:** Entwurf
- **Anforderung:** Die GUI MUSS einen laufenden Download pausieren und später an derselben Stelle fortsetzen können.
- **Akzeptanzkriterien:**
  - AK1: WENN ein pausierter Download fortgesetzt wird, DANN werden bereits übertragene Bytes nicht erneut geladen.
- **Details:** *(unbestätigt)* — UI-Texte und der API-Status `paused` existieren, das genaue Verhalten ist nicht dokumentiert.
- **Quelle:** UI-Texttabelle (shared.json) · https://lmstudio.ai/docs/developer/rest/download-status
