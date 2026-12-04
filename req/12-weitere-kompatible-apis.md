# 12 — Weitere kompatible APIs

Präfixe `ANT` (Anthropic-kompatibler Endpunkt, seit 0.4.1) und `DEC` (Endpunkte für Entscheidungsmodelle, seit 0.4.26).

Quellenbasis: <https://lmstudio.ai/docs/developer/anthropic-compat>, <https://lmstudio.ai/docs/developer/openai-compat/decisions>, <https://lmstudio.ai/docs/developer/jev-compat>, Changelog 0.4.1–0.4.26. Beide Bereiche sind in der Referenz nur auf Beispielniveau dokumentiert.

## Anthropic-kompatible API

### ANT-001 — Messages-Endpunkt
- **Priorität:** SOLL  ·  **Engine-Bezug:** neutral  ·  **Status:** Entwurf
- **Anforderung:** `POST /v1/messages` MUSS Anfragen im Format der Anthropic Messages API mit lokalen Modellen beantworten.
- **Akzeptanzkriterien:**
  - AK1: GEGEBEN der offizielle Anthropic-Client mit Basis-URL des Servers (ohne `/v1`), WENN eine Nachricht mit `model`, `max_tokens` und `messages` gesendet wird, DANN liefert er ein fehlerfrei geparstes Ergebnis.
  - AK2: WENN im `messages`-Array Einträge der Rolle `system` stehen, DANN werden sie als Systemanweisung behandelt.
  - AK3: `model` bezeichnet einen lokalen Modellschlüssel.
- **Quelle:** https://lmstudio.ai/docs/developer/anthropic-compat/messages · https://lmstudio.ai/changelog/lmstudio-v0.4.15

### ANT-002 — Streaming
- **Priorität:** SOLL  ·  **Engine-Bezug:** neutral  ·  **Status:** Entwurf
- **Anforderung:** WENN `stream: true` gesetzt ist, MUSS `/v1/messages` die Ereignisfolge der Anthropic-API liefern.
- **Akzeptanzkriterien:**
  - AK1: Der Stream enthält in dieser Reihenfolge `message_start`, je Inhaltsblock `content_block_start`, `content_block_delta`, `content_block_stop`, danach `message_delta` und `message_stop`.
- **Quelle:** https://lmstudio.ai/docs/developer/anthropic-compat/messages

### ANT-003 — Tool-Nutzung
- **Priorität:** SOLL  ·  **Engine-Bezug:** neutral  ·  **Status:** Entwurf
- **Anforderung:** `/v1/messages` MUSS Tool-Definitionen im Anthropic-Format annehmen und Tool-Aufrufe als `tool_use`-Inhaltsblöcke liefern.
- **Akzeptanzkriterien:**
  - AK1: WENN `tools` mit `name`, `description` und `input_schema` übergeben wird und das Modell ein Tool aufruft, DANN enthält die Antwort einen `tool_use`-Block und der Stoppgrund zeigt dies an.
  - AK2: WENN `tool_choice` gesetzt ist, DANN wird es beachtet.
  - AK3: WENN ein `input_schema` kein `properties`-Feld hat, DANN wird es dennoch akzeptiert.
  - AK4: FALLS das Modell einen ungültigen Tool-Aufruf erzeugt, DANN wird er so gemeldet, dass der Client den Fehler erkennen und fortfahren kann.
- **Quelle:** https://lmstudio.ai/docs/developer/anthropic-compat/messages · https://lmstudio.ai/changelog/lmstudio-v0.4.7

### ANT-004 — Authentifizierungsheader
- **Priorität:** SOLL  ·  **Engine-Bezug:** neutral  ·  **Status:** Entwurf
- **Anforderung:** `/v1/messages` MUSS das API-Token sowohl im Header `x-api-key` als auch als `Authorization: Bearer` annehmen.
- **Akzeptanzkriterien:**
  - AK1: GEGEBEN aktivierte Authentifizierung, WENN ein gültiges Token in einem der beiden Header steht, DANN wird die Anfrage bearbeitet.
  - AK2: GEGEBEN deaktivierte Authentifizierung, DANN ist der Header optional.
- **Abhängigkeiten:** SRV-010
- **Quelle:** https://lmstudio.ai/docs/developer/anthropic-compat

### ANT-005 — Reasoning-Steuerung
- **Priorität:** KANN  ·  **Engine-Bezug:** neutral  ·  **Status:** Entwurf
- **Anforderung:** `/v1/messages` MUSS die Reasoning-Stufe über `output_config.effort` und das `thinking`-Objekt steuerbar machen.
- **Akzeptanzkriterien:**
  - AK1: WENN `output_config.effort` einen der Werte `low`, `medium`, `high`, `max` hat, DANN wird die Reasoning-Stufe entsprechend gewählt.
  - AK2: WENN `thinking.type` gleich `disabled` ist, DANN wird kein Reasoning erzeugt.
- **Quelle:** https://lmstudio.ai/changelog/lmstudio-v0.4.9 · https://lmstudio.ai/changelog/lmstudio-v0.4.3

### ANT-006 — Eignung für Coding-Agenten
- **Priorität:** SOLL  ·  **Engine-Bezug:** neutral  ·  **Status:** Entwurf
- **Anforderung:** Der Anthropic-kompatible Endpunkt MUSS so vollständig sein, dass ein auf die Anthropic-API ausgelegter Coding-Agent mit einem lokalen Modell eine mehrstufige Aufgabe mit Tool-Aufrufen ausführen kann.
- **Akzeptanzkriterien:**
  - AK1: GEGEBEN ein solcher Agent mit Basis-URL des Servers und einem lokalen Modell mit ausreichend Kontext, WENN eine Aufgabe mit mehreren Datei- und Shell-Tool-Aufrufen gestellt wird, DANN läuft sie ohne Protokollfehler durch.
  - AK2: WENN der Agent aufeinanderfolgende Anfragen mit gleichem Präfix sendet, DANN wird der Prompt-Cache wiederverwendet.
- **Details:** Referenzszenario: Claude Code mit `ANTHROPIC_BASE_URL`; empfohlener Kontext über 25 000 Tokens. Analog nutzt Codex den Endpunkt `/v1/responses`.
- **Abhängigkeiten:** LOAD-042
- **Quelle:** https://lmstudio.ai/docs/integrations/claude-code · https://lmstudio.ai/blog/claudecode

## Entscheidungsmodelle

### DEC-001 — Entscheidungs-Endpunkt
- **Priorität:** KANN  ·  **Engine-Bezug:** neutral  ·  **Status:** Entwurf
- **Anforderung:** `POST /v1/decisions` MUSS zu einer Eingabe und einer Liste typisierter Fragen strukturierte Antworten eines geladenen Entscheidungsmodells liefern.
- **Akzeptanzkriterien:**
  - AK1: WENN `model`, `input` und `questions` mit Einträgen `{type, name, instructions}` übergeben werden, DANN enthält die Antwort `answers` mit je einer Antwort pro Frage.
  - AK2: FALLS `model` kein Entscheidungsmodell ist, DANN antwortet der Server mit einem Fehler.
  - AK3: WENN die Modellliste abgefragt wird, DANN sind Entscheidungsmodelle mit `type: "decision"` ausgewiesen.
- **Details:** Fragetyp `predicate` belegt; weitere Typen und vollständiges Schema *(unbestätigt)*.
- **Quelle:** https://lmstudio.ai/docs/developer/openai-compat/decisions · https://lmstudio.ai/changelog/lmstudio-v0.4.26

### DEC-002 — System-One-Endpunkt
- **Priorität:** KANN  ·  **Engine-Bezug:** llama.cpp  ·  **Status:** Entwurf
- **Anforderung:** `POST /v1/systemone` MUSS zu einem Zustand und benannten Fragen Antworten eines geladenen Entscheidungsmodells liefern.
- **Akzeptanzkriterien:**
  - AK1: WENN `model`, `state` und `questions` als Objekt `{<id>: {type, instructions}}` übergeben werden, DANN enthält die Antwort `answers` als Objekt mit denselben Schlüsseln.
  - AK2: WENN der Zustand Bilder als Base64-Daten-URL enthält und das Modell einen Bildadapter hat, DANN werden sie einbezogen.
- **Details:** Fragetypen `noul`, `choice`, `score`; Antwortformate *(unbestätigt)*.
- **Quelle:** https://lmstudio.ai/docs/developer/jev-compat/systemone
