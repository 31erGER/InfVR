# 06 — Inferenzparameter, Prompt-Template, Presets

Präfixe `INF` (Parameter je Vorhersage, Template, Reasoning, strukturierte Ausgabe) und `PRE` (Presets).

Quellenbasis: UI-Texttabelle (`config.json`), SDK-Schema <https://github.com/lmstudio-ai/lmstudio-js/blob/main/packages/lms-kv-config/src/schema.ts>, <https://lmstudio.ai/docs/app/advanced/prompt-template>, <https://lmstudio.ai/docs/app/presets>. Wertebereiche und Defaults stammen aus dem SDK-Schema.

## Parameter je Vorhersage

### INF-001 — Parameter-Seitenleiste
- **Priorität:** MUSS  ·  **Engine-Bezug:** neutral  ·  **Status:** Entwurf
- **Anforderung:** WO der Entwicklermodus aktiv ist, MUSS die GUI neben dem Chat alle Inferenzparameter zur Bearbeitung anbieten; Änderungen gelten für den aktuellen Chat.
- **Akzeptanzkriterien:**
  - AK1: WENN ein Parameter geändert wird, DANN gilt er ab der nächsten Generierung dieses Chats und nicht für andere Chats.
  - AK2: WENN ein Parameter vom Standard abweicht, DANN ist er als überschrieben markiert und einzeln zurücksetzbar.
  - AK3: WENN ein Parameter für die Engine des geladenen Modells nicht existiert, DANN wird er nicht angezeigt.
  - AK4: Jeder Parameter trägt eine kurze Erläuterung seiner Wirkung.
- **Abhängigkeiten:** APP-003
- **Quelle:** UI-Texttabelle (config.json) · https://lmstudio.ai/changelog/lmstudio-v0.4.17

### INF-002 — Temperatur
- **Priorität:** MUSS  ·  **Engine-Bezug:** neutral  ·  **Status:** Entwurf
- **Anforderung:** Das System MUSS die Sampling-Temperatur je Vorhersage einstellbar machen.
- **Akzeptanzkriterien:**
  - AK1: GEGEBEN Temperatur 0, WENN derselbe Prompt mehrfach generiert wird, DANN wird stets das wahrscheinlichste Token gewählt.
  - AK2: FALLS ein negativer Wert eingegeben wird, DANN wird er abgelehnt.
- **Details:** ≥ 0, Schritt 0,01, Default 0,8.
- **Quelle:** SDK-Schema

### INF-003 — Begrenzung der Antwortlänge
- **Priorität:** MUSS  ·  **Engine-Bezug:** neutral  ·  **Status:** Entwurf
- **Anforderung:** Das System MUSS die maximale Zahl erzeugter Tokens je Vorhersage begrenzbar machen.
- **Akzeptanzkriterien:**
  - AK1: GEGEBEN ein Limit n, WENN die Antwort n Tokens erreicht, DANN endet die Erzeugung mit dem Stoppgrund „maximale Tokenzahl erreicht".
  - AK2: GEGEBEN kein Limit, DANN endet die Erzeugung erst durch das Modell, einen Stopp-String oder das Kontextende.
- **Details:** Default aus; Vorgabewert bei Aktivierung 1000.
- **Quelle:** SDK-Schema · UI-Texttabelle (config.json)

### INF-004 — Sampling-Filter
- **Priorität:** MUSS  ·  **Engine-Bezug:** neutral  ·  **Status:** Entwurf
- **Anforderung:** Das System MUSS Top-K, Top-P und Min-P je Vorhersage einstellbar und einzeln abschaltbar machen.
- **Akzeptanzkriterien:**
  - AK1: GEGEBEN Top-K = 1, DANN wird stets das wahrscheinlichste Token gewählt.
  - AK2: WENN Top-P oder Min-P deaktiviert ist, DANN wirkt der jeweilige Filter nicht.
  - AK3: FALLS ein Wert außerhalb des Bereichs eingegeben wird, DANN wird er abgelehnt.
- **Details:** Top-K −1…500 (Default 40); Top-P 0–1 (an, 0,95); Min-P 0–1 (an, 0,05).
- **Quelle:** SDK-Schema

### INF-005 — Wiederholungsstrafen
- **Priorität:** SOLL  ·  **Engine-Bezug:** neutral  ·  **Status:** Entwurf
- **Anforderung:** Das System MUSS eine Wiederholungsstrafe sowie Präsenz- und Häufigkeitsstrafe je Vorhersage einstellbar machen.
- **Akzeptanzkriterien:**
  - AK1: GEGEBEN Wiederholungsstrafe 1,0, DANN wirkt keine Strafe.
  - AK2: WENN eine Strafe deaktiviert ist, DANN wird sie nicht an die Engine übergeben.
- **Details:** Wiederholungsstrafe an, 1,1. Präsenz- und Häufigkeitsstrafe aus, 0,0 (in der Referenz nur llama.cpp; Präsenzstrafe seit 0.4.7).
- **Quelle:** SDK-Schema · https://lmstudio.ai/changelog/lmstudio-v0.4.7

### INF-006 — Stopp-Strings
- **Priorität:** MUSS  ·  **Engine-Bezug:** neutral  ·  **Status:** Entwurf
- **Anforderung:** Das System MUSS eine Liste von Zeichenketten annehmen, bei deren Auftreten die Erzeugung endet.
- **Akzeptanzkriterien:**
  - AK1: WENN die Ausgabe einen Stopp-String erreicht, DANN endet die Erzeugung, der Stopp-String ist nicht Teil der Antwort und der Stoppgrund lautet „Stopp-String gefunden".
  - AK2: WENN die Statistik abgefragt wird, DANN nennt sie den auslösenden String.
- **Quelle:** UI-Texttabelle (config.json) · SDK (`stopString`)

### INF-007 — Weitere Sampler
- **Priorität:** KANN  ·  **Engine-Bezug:** llama.cpp  ·  **Status:** Entwurf
- **Anforderung:** Das System MUSS die Sampler XTC, Tail-Free und Locally Typical je Vorhersage einstellbar machen.
- **Akzeptanzkriterien:**
  - AK1: WENN ein Sampler aktiviert und parametrisiert ist, DANN wird er an die Engine übergeben; deaktivierte Sampler wirken nicht.
- **Details:** XTC-Wahrscheinlichkeit 0–1 (0,5), XTC-Schwelle 0–0,5 (0,1), Tail-Free 0–1 (0,95), Typical 0–1 (0,9); alle standardmäßig aus.
- **Quelle:** SDK-Schema

### INF-010 — Strategie bei Kontextüberlauf
- **Priorität:** MUSS  ·  **Engine-Bezug:** neutral  ·  **Status:** Entwurf
- **Anforderung:** Das System MUSS je Vorhersage wählbar machen, wie verfahren wird, wenn der Verlauf die Kontextlänge übersteigt.
- **Akzeptanzkriterien:**
  - AK1: GEGEBEN „Mitte kürzen", WENN der Verlauf zu lang ist, DANN bleiben Systemprompt und erste Benutzernachricht erhalten und Nachrichten aus der Mitte entfallen.
  - AK2: GEGEBEN „gleitendes Fenster", DANN entfallen die jeweils ältesten Nachrichten.
  - AK3: GEGEBEN „am Limit stoppen", DANN endet die Erzeugung mit dem Stoppgrund „Kontextlänge erreicht".
- **Details:** Werte `truncateMiddle` (Default), `rollingWindow`, `stopAtLimit`.
- **Quelle:** https://lmstudio.ai/docs/typescript/api-reference/llm-prediction-config-input

## Strukturierte Ausgabe

### INF-020 — Ausgabe nach JSON-Schema
- **Priorität:** MUSS  ·  **Engine-Bezug:** neutral  ·  **Status:** Entwurf
- **Anforderung:** WENN ein JSON-Schema vorgegeben ist, MUSS das System die Erzeugung so einschränken, dass die vollständige Ausgabe gültiges JSON gemäß diesem Schema ist.
- **Akzeptanzkriterien:**
  - AK1: GEGEBEN ein Schema mit Pflichtfeldern, WENN eine Antwort vollständig erzeugt wird, DANN validiert sie gegen das Schema.
  - AK2: WENN das Schema in der GUI-Seitenleiste eingetragen wird, DANN gilt es für den aktuellen Chat.
  - AK3: FALLS das Schema syntaktisch ungültig ist, DANN wird es mit Fehlermeldung abgelehnt.
- **Details:** Referenz: llama.cpp über Grammatik-Sampling, MLX über Outlines. Die unterstützte Schema-Teilmenge ist nicht dokumentiert.
- **Quelle:** https://lmstudio.ai/docs/developer/openai-compat/structured-output · https://lmstudio.ai/blog/lmstudio-v0.3.4

### INF-021 — Ausgabe nach Grammatik
- **Priorität:** KANN  ·  **Engine-Bezug:** llama.cpp  ·  **Status:** Entwurf
- **Anforderung:** Das System MUSS die Erzeugung über das SDK durch eine formale Grammatik (GBNF) einschränken können.
- **Akzeptanzkriterien:**
  - AK1: GEGEBEN eine Grammatik, WENN eine Antwort vollständig erzeugt wird, DANN ist sie ein Wort dieser Grammatik.
- **Details:** Nur SDK; über REST *(unbestätigt)*.
- **Quelle:** https://lmstudio.ai/blog/lmstudio-v0.3.14

## Reasoning

### INF-030 — Erkennung von Reasoning-Abschnitten
- **Priorität:** MUSS  ·  **Engine-Bezug:** neutral  ·  **Status:** Entwurf
- **Anforderung:** Das System MUSS Reasoning-Abschnitte in der Modellausgabe anhand konfigurierbarer Start- und Endmarken erkennen und getrennt vom Antworttext führen.
- **Akzeptanzkriterien:**
  - AK1: GEGEBEN die Standardmarken, WENN das Modell `<think>…</think>` ausgibt, DANN wird der Inhalt als Reasoning geführt und ist nicht Teil des Antworttexts.
  - AK2: WENN die Marken je Modell geändert werden, DANN gilt die Erkennung für die neuen Marken.
  - AK3: WENN die Erkennung abgeschaltet ist, DANN erscheinen die Marken unverändert im Antworttext.
- **Quelle:** https://lmstudio.ai/blog/lmstudio-v0.3.10 · SDK-Schema (`reasoningParsing`)

### INF-031 — Reasoning schalten und begrenzen
- **Priorität:** SOLL  ·  **Engine-Bezug:** neutral  ·  **Status:** Entwurf
- **Anforderung:** WO das Prompt-Template des Modells es unterstützt, MUSS das System Reasoning je Vorhersage ein- und ausschaltbar und sein Token-Budget begrenzbar machen.
- **Akzeptanzkriterien:**
  - AK1: WENN Reasoning ausgeschaltet ist, DANN enthält die Ausgabe keinen Reasoning-Abschnitt.
  - AK2: GEGEBEN ein Budget von n Tokens, WENN das Reasoning n Tokens erreicht, DANN wird es beendet und die Antwort beginnt.
  - AK3: WENN die Modellinformation abgefragt wird, DANN nennt sie die für dieses Modell zulässigen Reasoning-Stufen und den Standard.
- **Details:** Stufen in der API: `off`, `on`, `low`, `medium`, `high`.
- **Quelle:** https://lmstudio.ai/blog/lmstudio-v0.3.19 · https://lmstudio.ai/changelog/lmstudio-v0.4.8

## Prompt-Template

### INF-040 — Prompt-Template aus Modellmetadaten
- **Priorität:** MUSS  ·  **Engine-Bezug:** neutral  ·  **Status:** Entwurf
- **Anforderung:** Das System MUSS Chat-Verläufe mit dem in den Modellmetadaten hinterlegten Jinja-Template in den Prompt umwandeln.
- **Akzeptanzkriterien:**
  - AK1: GEGEBEN ein Modell mit eingebettetem Template, WENN ein Chat generiert wird, DANN entspricht der an das Modell übergebene Prompt der Ausgabe dieses Templates.
  - AK2: WENN eine Textvervollständigung ohne Chat angefragt wird, DANN wird kein Template angewendet.
  - AK3: FALLS dem Modell ein Template fehlt, DANN verlangt die GUI eine manuelle Angabe.
- **Quelle:** https://lmstudio.ai/docs/app/advanced/prompt-template

### INF-041 — Prompt-Template überschreiben
- **Priorität:** SOLL  ·  **Engine-Bezug:** neutral  ·  **Status:** Entwurf
- **Anforderung:** Das System MUSS das Prompt-Template je Modell überschreibbar machen, wahlweise als Jinja-Template oder über einzelne Präfixe und Suffixe je Rolle.
- **Akzeptanzkriterien:**
  - AK1: WENN ein eigenes Jinja-Template gespeichert ist, DANN wird es statt des eingebetteten verwendet.
  - AK2: GEGEBEN der manuelle Modus, WENN Texte vor und nach System-, Benutzer- und Assistentennachrichten eingetragen sind, DANN wird der Prompt daraus zusammengesetzt.
  - AK3: FALLS das Template nicht parsbar ist oder die Nachrichtenvariable nicht verwendet, DANN zeigt die GUI eine Warnung.
  - AK4: WENN zusätzliche Stopp-Strings zum Template eingetragen sind, DANN gelten sie für jede Vorhersage mit diesem Modell.
- **Details:** Seit 0.4.17 Ladeparameter (Laden › Erweitert).
- **Abhängigkeiten:** MOD-021
- **Quelle:** https://lmstudio.ai/docs/app/advanced/prompt-template · https://lmstudio.ai/changelog/lmstudio-v0.4.17

### INF-050 — Modellspezifische Zusatzfelder
- **Priorität:** KANN  ·  **Engine-Bezug:** neutral  ·  **Status:** Entwurf
- **Anforderung:** WO die Modelldefinition eigene Einstellfelder deklariert, MUSS die GUI diese in der Parameter-Seitenleiste anzeigen und ihre Wirkung anwenden.
- **Akzeptanzkriterien:**
  - AK1: GEGEBEN ein Modell mit einem booleschen Zusatzfeld, das eine Template-Variable setzt, WENN das Feld umgeschaltet wird, DANN ändert sich der erzeugte Prompt entsprechend.
- **Abhängigkeiten:** VMOD-004
- **Quelle:** https://lmstudio.ai/blog/lmstudio-v0.3.16 · https://lmstudio.ai/docs/app/modelyaml

## Presets

### PRE-001 — Preset speichern
- **Priorität:** MUSS  ·  **Engine-Bezug:** neutral  ·  **Status:** Entwurf
- **Anforderung:** Die GUI MUSS den Systemprompt und die Inferenzparameter eines Chats als benanntes Preset speichern.
- **Akzeptanzkriterien:**
  - AK1: WENN „als neues Preset speichern" gewählt und ein Name vergeben wird, DANN erscheint das Preset in der Presetauswahl aller Chats.
  - AK2: WENN ein gewähltes Preset geändert, aber nicht gespeichert ist, DANN ist es als ungespeichert markiert und die Änderung lässt sich speichern oder verwerfen.
  - AK3: WENN beim Speichern neue Felder hinzukämen, DANN kann gewählt werden, ob alle, nur bereits enthaltene oder ausgewählte Felder gespeichert werden.
- **Quelle:** https://lmstudio.ai/docs/app/presets · UI-Texttabelle (config.json)

### PRE-002 — Preset anwenden
- **Priorität:** MUSS  ·  **Engine-Bezug:** neutral  ·  **Status:** Entwurf
- **Anforderung:** WENN ein Preset in einem Chat gewählt wird, MUSS die GUI dessen Werte auf Systemprompt und Parameter des Chats anwenden.
- **Akzeptanzkriterien:**
  - AK1: WENN ein Preset gewählt wird, DANN zeigen Systemprompt und Parameter dessen Werte und die nächste Generierung verwendet sie.
  - AK2: WENN das Preset abgewählt wird, DANN gelten wieder die Standardwerte des Modells.
  - AK3: WENN der Chat erneut geöffnet wird, DANN ist das zugeordnete Preset weiterhin gewählt.
- **Quelle:** https://lmstudio.ai/blog/lmstudio-v0.3.3

### PRE-003 — Umfang eines Presets
- **Priorität:** MUSS  ·  **Engine-Bezug:** neutral  ·  **Status:** Entwurf
- **Anforderung:** Ein Preset MUSS ausschließlich Systemprompt und Inferenzparameter enthalten; Ladeparameter sind standardmäßig nicht Teil eines Presets.
- **Akzeptanzkriterien:**
  - AK1: WENN ein Preset angewendet wird, DANN wird kein Modell neu geladen.
  - AK2: GEGEBEN die experimentelle Einstellung „Ladekonfiguration in Presets", DANN kann ein Preset zusätzlich Ladeparameter tragen, die getrennt ausgewiesen werden.
- **Quelle:** https://lmstudio.ai/docs/app/presets

### PRE-004 — Presets als Dateien
- **Priorität:** SOLL  ·  **Engine-Bezug:** neutral  ·  **Status:** Entwurf
- **Anforderung:** Die Anwendung MUSS jedes Preset als eigene JSON-Datei im Datenverzeichnis speichern und Presets als Datei im- und exportieren.
- **Akzeptanzkriterien:**
  - AK1: WENN ein Preset exportiert wird, DANN entsteht eine Datei, die auf einem anderen Gerät importiert dieselben Werte ergibt.
  - AK2: WENN mehrere Preset-Dateien per Drag-and-drop importiert werden, DANN zeigt ein Ergebnisdialog je Datei Erfolg, „existiert bereits" oder „ungültig".
- **Details:** Referenz: `~/.lmstudio/config-presets/`.
- **Abhängigkeiten:** APP-024
- **Quelle:** https://lmstudio.ai/docs/app/presets/import

### PRE-005 — Preset in API-Anfragen
- **Priorität:** KANN  ·  **Engine-Bezug:** neutral  ·  **Status:** Entwurf
- **Anforderung:** Das System MUSS ein gespeichertes Preset per Bezeichner in SDK- und REST-Anfragen anwendbar machen.
- **Akzeptanzkriterien:**
  - AK1: GEGEBEN ein gespeichertes Preset, WENN eine Anfrage es benennt, DANN gelten dessen Werte, sofern die Anfrage sie nicht explizit überschreibt.
- **Details:** Seit 0.3.14; Feldname in REST *(unbestätigt)*.
- **Quelle:** https://lmstudio.ai/blog/lmstudio-v0.3.14

Veröffentlichen und Abrufen von Presets über den Hub: siehe HUB-003 bis HUB-005.
