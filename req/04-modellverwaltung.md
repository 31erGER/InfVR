# 04 — Verwaltung lokaler Modelle

Präfix `MOD`. Bestand, Ablage und modellbezogene Voreinstellungen.

Quellenbasis: <https://lmstudio.ai/docs/app/advanced/import-model>, <https://lmstudio.ai/docs/app/advanced/per-model>, Release Notes, UI-Texttabelle (`models.json`).

## Bestand

### MOD-001 — Liste lokaler Modelle
- **Priorität:** MUSS  ·  **Engine-Bezug:** neutral  ·  **Status:** Entwurf
- **Anforderung:** Die GUI MUSS alle im Modellverzeichnis vorhandenen Modelle mit ihren Kenndaten auflisten.
- **Akzeptanzkriterien:**
  - AK1: WENN der Bereich geöffnet wird, DANN zeigt eine Kopfzeile die Zahl der Modelle und den belegten Speicherplatz.
  - AK2: WENN die Liste angezeigt wird, DANN enthält jede Zeile mindestens Name, Publisher, Modellschlüssel, Architektur, Parameterzahl, Variante/Quantisierung, Format, Größe und Änderungsdatum.
  - AK3: WENN Spalten über das Kopfzeilenmenü ein- oder ausgeblendet werden, DANN bleibt die Auswahl erhalten.
  - AK4: WENN ein Filtertext eingegeben wird, DANN zeigt die Liste nur passende Modelle.
- **Quelle:** UI-Texttabelle (models.json) · https://lmstudio.ai/blog/0.4.0

### MOD-002 — Trennung nach Modelltyp
- **Priorität:** MUSS  ·  **Engine-Bezug:** neutral  ·  **Status:** Entwurf
- **Anforderung:** Die GUI MUSS Sprachmodelle und Embedding-Modelle getrennt ausweisen.
- **Akzeptanzkriterien:**
  - AK1: WENN die Liste angezeigt wird, DANN ist für jedes Modell erkennbar, ob es ein LLM oder ein Embedding-Modell ist, und die Liste lässt sich auf einen Typ einschränken.
- **Quelle:** https://lmstudio.ai/blog/lmstudio-v0.3.9

### MOD-003 — Fähigkeitskennzeichen
- **Priorität:** MUSS  ·  **Engine-Bezug:** neutral  ·  **Status:** Entwurf
- **Anforderung:** Die GUI MUSS je Modell kennzeichnen, ob es Bildeingabe unterstützt, für Tool-Nutzung trainiert ist und Reasoning beherrscht.
- **Akzeptanzkriterien:**
  - AK1: GEGEBEN ein bildfähiges Modell, DANN trägt es in Liste und Modelllader ein entsprechendes Kennzeichen.
  - AK2: GEGEBEN ein Modell mit nativer Tool-Unterstützung, DANN trägt es ein entsprechendes Kennzeichen.
- **Quelle:** UI-Texttabelle (models.json) · https://lmstudio.ai/docs/developer/openai-compat/tools

### MOD-004 — Kontextaktionen je Modell
- **Priorität:** SOLL  ·  **Engine-Bezug:** neutral  ·  **Status:** Entwurf
- **Anforderung:** Die GUI MUSS je Modell Aktionen zum Kopieren von Pfad und Bezeichner, zum Anzeigen der Rohmetadaten und zum Öffnen der Quellseite anbieten.
- **Akzeptanzkriterien:**
  - AK1: WENN „Standardbezeichner kopieren" gewählt wird, DANN enthält die Zwischenablage den Namen, unter dem das Modell in der API angesprochen wird.
  - AK2: WENN „Rohmetadaten anzeigen" gewählt wird, DANN werden die in der Modelldatei eingebetteten Metadaten angezeigt.
  - AK3: WENN „Oben anheften" gewählt wird, DANN steht das Modell in Liste und Lader vor allen nicht angehefteten.
- **Quelle:** UI-Texttabelle (models.json) · https://lmstudio.ai/blog/lmstudio-v0.3.2

### MOD-005 — Modell löschen
- **Priorität:** MUSS  ·  **Engine-Bezug:** neutral  ·  **Status:** Entwurf
- **Anforderung:** Die GUI MUSS ein lokales Modell nach Bestätigung mit allen zugehörigen Dateien löschen.
- **Akzeptanzkriterien:**
  - AK1: WENN „Löschen" gewählt wird, DANN erscheint eine Bestätigung mit dem Hinweis, dass der Vorgang unumkehrbar ist.
  - AK2: WENN bestätigt wird, DANN sind die Dateien entfernt, der Speicherplatz in der Kopfzeile ist aktualisiert und das Modell erscheint in keiner Auswahl mehr.
  - AK3: FALLS das Modell geladen ist, DANN wird es vor dem Löschen entladen oder das Löschen mit Hinweis verweigert.
- **Quelle:** UI-Texttabelle (models.json)

## Ablage und Import

### MOD-010 — Struktur des Modellverzeichnisses
- **Priorität:** MUSS  ·  **Engine-Bezug:** neutral  ·  **Status:** Entwurf
- **Anforderung:** Die Anwendung MUSS Modelle in der Struktur `<modellverzeichnis>/<publisher>/<modell>/<dateien>` ablegen und jede Datei, die dieser Struktur entspricht, als Modell erkennen.
- **Akzeptanzkriterien:**
  - AK1: WENN eine Modelldatei manuell in diese Struktur gelegt und „Modellliste aktualisieren" gewählt wird, DANN erscheint das Modell in der Liste.
  - AK2: WENN ein Ordner der Struktur ein symbolischer Link ist, DANN wird ihm gefolgt.
  - AK3: FALLS eine Datei nicht indiziert werden kann, DANN wird sie mit Fehlerursache in einer Problemliste aufgeführt, ohne die übrige Indizierung zu stoppen.
- **Quelle:** https://lmstudio.ai/docs/app/advanced/import-model · https://lmstudio.ai/blog/lmstudio-v0.3.19

### MOD-011 — Modellverzeichnis ändern
- **Priorität:** SOLL  ·  **Engine-Bezug:** neutral  ·  **Status:** Entwurf
- **Anforderung:** Die GUI MUSS den Speicherort des Modellverzeichnisses änderbar und auf den Standard zurücksetzbar machen.
- **Akzeptanzkriterien:**
  - AK1: WENN ein neues Verzeichnis gewählt wird, DANN werden Modelle künftig dorthin geladen und die Liste zeigt dessen Inhalt.
  - AK2: FALLS das Installationsverzeichnis der Anwendung gewählt wird, DANN wird die Auswahl abgelehnt.
- **Quelle:** https://lmstudio.ai/docs/app/basics/download-model · https://lmstudio.ai/changelog/lmstudio-v0.4.7

## Voreinstellungen je Modell

### MOD-020 — Standard-Ladeeinstellungen je Modell
- **Priorität:** MUSS  ·  **Engine-Bezug:** neutral  ·  **Status:** Entwurf
- **Anforderung:** Die Anwendung MUSS je Modell Standardwerte für alle Ladeparameter speichern und bei jedem Laden dieses Modells anwenden, unabhängig vom Auslöser.
- **Akzeptanzkriterien:**
  - AK1: GEGEBEN gespeicherte Standardwerte, WENN das Modell über GUI, CLI oder bedarfsgesteuert durch eine API-Anfrage geladen wird, DANN gelten diese Werte, sofern der Aufruf sie nicht ausdrücklich überschreibt.
  - AK2: WENN im Lader „Einstellungen merken" gesetzt ist, DANN werden die dort gewählten Werte als Standard gespeichert.
  - AK3: WENN ein Parameter vom Vorgabewert abweicht, DANN ist er in der Übersicht als überschrieben gekennzeichnet.
- **Abhängigkeiten:** LOAD-002
- **Quelle:** https://lmstudio.ai/docs/app/advanced/per-model

### MOD-021 — Standard-Inferenzeinstellungen je Modell
- **Priorität:** SOLL  ·  **Engine-Bezug:** neutral  ·  **Status:** Entwurf
- **Anforderung:** Die Anwendung MUSS je Modell Standardwerte für Inferenzparameter und das Prompt-Template speichern.
- **Akzeptanzkriterien:**
  - AK1: GEGEBEN ein gespeicherter Standardwert für die Temperatur, WENN ein neuer Chat mit dem Modell beginnt, DANN ist dieser Wert voreingestellt.
  - AK2: GEGEBEN ein überschriebenes Prompt-Template, WENN das Modell über die API angefragt wird, DANN wird das überschriebene Template verwendet.
- **Abhängigkeiten:** INF-001, INF-040
- **Quelle:** https://lmstudio.ai/docs/app/advanced/prompt-template

### MOD-022 — Modelltyp überschreiben
- **Priorität:** KANN  ·  **Engine-Bezug:** neutral  ·  **Status:** Entwurf
- **Anforderung:** Die GUI MUSS den erkannten Typ eines Modells überschreiben lassen, sodass ein LLM als Embedding-Modell verwendet werden kann.
- **Akzeptanzkriterien:**
  - AK1: WENN der Typ eines Modells auf „Embedding" gestellt wird, DANN erscheint es unter den Embedding-Modellen und ist über den Embedding-Endpunkt nutzbar.
- **Quelle:** https://lmstudio.ai/blog/lmstudio-v0.3.16

### MOD-023 — Standardvariante
- **Priorität:** SOLL  ·  **Engine-Bezug:** neutral  ·  **Status:** Entwurf
- **Anforderung:** WO ein Modell in mehreren Varianten lokal vorliegt, MUSS die GUI eine davon als Standard für den Modellschlüssel festlegen lassen.
- **Akzeptanzkriterien:**
  - AK1: WENN eine Standardvariante gewählt ist, DANN lädt eine Anfrage mit dem Modellschlüssel ohne Variantenangabe diese Variante.
  - AK2: WENN der Schlüssel mit `@variante` angegeben wird, DANN wird die benannte Variante geladen.
- **Quelle:** https://lmstudio.ai/blog/lmstudio-v0.3.28

### MOD-024 — Virtuelles Modell aus Einstellungen anlegen
- **Priorität:** KANN  ·  **Engine-Bezug:** neutral  ·  **Status:** Entwurf
- **Anforderung:** Die GUI MUSS aus einem Basismodell und einer Konfiguration ein neues Modell mit eigenem Schlüssel anlegen, ohne die Gewichte zu duplizieren.
- **Akzeptanzkriterien:**
  - AK1: WENN „als virtuelles Modell speichern" gewählt wird, DANN erscheint ein neuer Eintrag mit eigenem Schlüssel, dessen zusätzlicher Platzbedarf vernachlässigbar ist.
  - AK2: WENN das virtuelle Modell geladen wird, DANN gelten die gebündelten Einstellungen.
  - AK3: FALLS das Basismodell fehlt, DANN wird das virtuelle Modell als fehlerhaft mit Ursache gekennzeichnet.
- **Abhängigkeiten:** VMOD-001
- **Quelle:** UI-Texttabelle (models.json, developer.json)
