# 10 — OpenAI-kompatible API

Präfix `OAI`. Endpunkte unter `/v1`, die das Verhalten der OpenAI-API nachbilden, sodass bestehende Clients nur die Basis-URL ändern müssen.

Quellenbasis: <https://lmstudio.ai/docs/developer/openai-compat> und Unterseiten, <https://lmstudio.ai/docs/developer/api-changelog>, Release Notes. Wo die Referenz auf die OpenAI-Spezifikation verweist, ist diese maßgeblich. Eine offizielle Liste nicht unterstützter Parameter existiert nicht.

## Grundlagen

### OAI-001 — Kompatibilität mit OpenAI-Clients
- **Priorität:** MUSS  ·  **Engine-Bezug:** neutral  ·  **Status:** Entwurf
- **Anforderung:** Der Server MUSS unter `/v1` die Endpunkte `GET /models`, `POST /chat/completions`, `POST /completions`, `POST /embeddings` und `POST /responses` so bereitstellen, dass offizielle OpenAI-Clientbibliotheken nach Änderung der Basis-URL ohne Codeanpassung funktionieren.
- **Akzeptanzkriterien:**
  - AK1: GEGEBEN der offizielle OpenAI-Client für Python und für JavaScript mit Basis-URL des Servers, WENN je Endpunkt ein Standardaufruf ausgeführt wird, DANN liefert er ein vom Client fehlerfrei geparstes Ergebnis.
  - AK2: GEGEBEN deaktivierte Authentifizierung, WENN ein beliebiger API-Schlüssel übergeben wird, DANN wird die Anfrage bearbeitet.
  - AK3: FALLS ein nicht unterstützter Endpunkt aufgerufen wird, DANN antwortet der Server mit 404 und Fehlerobjekt.
- **Quelle:** https://lmstudio.ai/docs/developer/openai-compat

### OAI-002 — Modellliste
- **Priorität:** MUSS  ·  **Engine-Bezug:** neutral  ·  **Status:** Entwurf
- **Anforderung:** `GET /v1/models` MUSS die über die API nutzbaren Modelle im OpenAI-Listenformat liefern.
- **Akzeptanzkriterien:**
  - AK1: GEGEBEN aktiviertes JIT-Laden, DANN enthält die Liste alle lokal vorhandenen Modelle.
  - AK2: GEGEBEN deaktiviertes JIT-Laden, DANN enthält die Liste nur geladene Instanzen.
  - AK3: Jede `id` der Liste ist als `model` in Inferenzanfragen verwendbar.
- **Abhängigkeiten:** SRV-021
- **Quelle:** https://lmstudio.ai/docs/developer/openai-compat/models · https://lmstudio.ai/blog/lmstudio-v0.3.5

## Chat Completions

### OAI-010 — Chat-Vervollständigung
- **Priorität:** MUSS  ·  **Engine-Bezug:** neutral  ·  **Status:** Entwurf
- **Anforderung:** `POST /v1/chat/completions` MUSS zu einer Nachrichtenliste eine Antwort im OpenAI-Format erzeugen und das Prompt-Template des Modells anwenden.
- **Akzeptanzkriterien:**
  - AK1: WENN `model` und `messages` übergeben werden, DANN enthält die Antwort `choices[0].message.content`, `finish_reason` und `usage`.
  - AK2: WENN `temperature`, `top_p`, `max_tokens`, `stop`, `seed`, `presence_penalty`, `frequency_penalty` oder `logit_bias` gesetzt sind, DANN wirken sie auf die Erzeugung.
  - AK3: WENN ein Parameter den Wert `null` hat, DANN wird er wie nicht gesetzt behandelt.
  - AK4: `usage.prompt_tokens` schließt Systemprompt und Tool-Definitionen ein.
- **Quelle:** https://lmstudio.ai/docs/developer/openai-compat/chat-completions

### OAI-011 — Streaming
- **Priorität:** MUSS  ·  **Engine-Bezug:** neutral  ·  **Status:** Entwurf
- **Anforderung:** WENN `stream: true` gesetzt ist, MUSS der Server die Antwort als Server-Sent Events im OpenAI-Chunk-Format liefern.
- **Akzeptanzkriterien:**
  - AK1: WENN gestreamt wird, DANN trägt jeder Chunk ein `choices[].delta` und der Stream endet mit `data: [DONE]`.
  - AK2: WENN `stream_options.include_usage` gesetzt ist, DANN enthält der letzte Chunk vor dem Ende die Nutzungsdaten.
  - AK3: WENN der Client die Verbindung schließt, DANN bricht der Server die Erzeugung ab.
- **Quelle:** https://lmstudio.ai/docs/developer/api-changelog

### OAI-012 — Erweiterungen gegenüber OpenAI
- **Priorität:** SOLL  ·  **Engine-Bezug:** neutral  ·  **Status:** Entwurf
- **Anforderung:** `POST /v1/chat/completions` MUSS zusätzlich zu den OpenAI-Parametern `top_k`, `repeat_penalty`, `ttl` und `draft_model` annehmen.
- **Akzeptanzkriterien:**
  - AK1: WENN `top_k` oder `repeat_penalty` gesetzt ist, DANN wirkt der Wert auf das Sampling.
  - AK2: WENN die Anfrage ein Modell per JIT lädt und `ttl` in Sekunden trägt, DANN gilt diese Leerlaufzeit für die Instanz.
  - AK3: WENN `draft_model` gesetzt ist, DANN wird mit spekulativem Dekodieren erzeugt.
  - AK4: FALLS ein unbekannter Zusatzparameter übergeben wird, DANN wird die Anfrage nicht allein deshalb abgelehnt.
- **Abhängigkeiten:** SRV-020, LOAD-030
- **Quelle:** https://lmstudio.ai/docs/developer/core/ttl-and-auto-evict · https://lmstudio.ai/blog/lmstudio-v0.3.10

### OAI-013 — Reasoning in der Antwort
- **Priorität:** MUSS  ·  **Engine-Bezug:** neutral  ·  **Status:** Entwurf
- **Anforderung:** WENN ein Modell Reasoning erzeugt, MUSS der Server es getrennt vom Antworttext in einem eigenen Feld liefern.
- **Akzeptanzkriterien:**
  - AK1: GEGEBEN die Standardeinstellung, WENN das Modell Reasoning erzeugt, DANN steht es in `message.reasoning_content` bzw. beim Streaming in `delta.reasoning_content` und nicht in `content`.
  - AK2: WENN die Trennung in den Einstellungen abgeschaltet ist, DANN erscheint das Reasoning mit seinen Marken inline in `content`.
  - AK3: WENN `reasoning_effort` gesetzt ist, DANN wird die Reasoning-Stufe entsprechend gewählt und `usage` weist die Reasoning-Tokens aus.
- **Details:** Trennung standardmäßig an seit 0.4.7; `reasoning_effort` seit 0.4.8.
- **Abhängigkeiten:** INF-030, INF-031
- **Quelle:** https://lmstudio.ai/blog/lmstudio-v0.3.9 · https://lmstudio.ai/changelog/lmstudio-v0.4.7 · https://lmstudio.ai/changelog/lmstudio-v0.4.8

### OAI-014 — Bildeingabe
- **Priorität:** SOLL  ·  **Engine-Bezug:** neutral  ·  **Status:** Entwurf
- **Anforderung:** `POST /v1/chat/completions` MUSS Bilder als `image_url`-Inhaltsteile annehmen, sowohl als Daten-URL als auch als entfernte URL.
- **Akzeptanzkriterien:**
  - AK1: GEGEBEN ein bildfähiges Modell, WENN eine Nachricht einen `image_url`-Teil mit Base64-Daten-URL enthält, DANN bezieht die Antwort das Bild ein.
  - AK2: FALLS das Modell keine Bilder unterstützt, DANN antwortet der Server mit einem Fehler, ohne das Modell zu laden.
- **Details:** Formate JPEG, PNG, WebP.
- **Quelle:** https://lmstudio.ai/changelog/lmstudio-v0.3.39

### OAI-015 — Strukturierte Ausgabe
- **Priorität:** MUSS  ·  **Engine-Bezug:** neutral  ·  **Status:** Entwurf
- **Anforderung:** WENN `response_format` vom Typ `json_schema` übergeben wird, MUSS `choices[0].message.content` ein JSON-String sein, der dem Schema entspricht.
- **Akzeptanzkriterien:**
  - AK1: GEGEBEN `response_format: {type: "json_schema", json_schema: {name, strict, schema}}`, WENN die Antwort vollständig ist, DANN validiert der geparste Inhalt gegen `schema`.
  - AK2: WENN `response_format: {type: "text"}` übergeben wird, DANN wird die Ausgabe nicht eingeschränkt.
- **Details:** Modus `json_object` *(unbestätigt)*.
- **Abhängigkeiten:** INF-020
- **Quelle:** https://lmstudio.ai/docs/developer/openai-compat/structured-output

## Tool-Nutzung

### OAI-020 — Tool-Definitionen und Tool-Aufrufe
- **Priorität:** MUSS  ·  **Engine-Bezug:** neutral  ·  **Status:** Entwurf
- **Anforderung:** WENN eine Anfrage `tools` enthält, MUSS der Server vom Modell angeforderte Tool-Aufrufe geparst im OpenAI-Format liefern.
- **Akzeptanzkriterien:**
  - AK1: WENN das Modell ein Tool aufruft, DANN enthält die Antwort `message.tool_calls[]` mit `id`, `type: "function"`, `function.name` und `function.arguments` als JSON-String, und `finish_reason` ist `tool_calls`.
  - AK2: WENN der Client das Ergebnis als Nachricht mit `role: "tool"` zurücksendet, DANN setzt das Modell mit diesem Ergebnis fort.
  - AK3: FALLS die Ausgabe des Modells nicht als Tool-Aufruf parsbar ist, DANN steht der Rohtext in `message.content`.
  - AK4: WENN `tools` leer oder `null` ist, DANN verhält sich die Anfrage wie ohne Tools.
  - AK5: Tool-Aufrufe innerhalb eines Reasoning-Abschnitts werden nicht als Aufruf geparst.
- **Quelle:** https://lmstudio.ai/docs/developer/openai-compat/tools · https://lmstudio.ai/changelog/lmstudio-v0.4.7

### OAI-021 — Tool-Unterstützung für alle Modelle
- **Priorität:** SOLL  ·  **Engine-Bezug:** neutral  ·  **Status:** Entwurf
- **Anforderung:** WO das Prompt-Template eines Modells keine Tools kennt, MUSS der Server ein eigenes Tool-Format per Systemprompt vorgeben und dessen Aufrufe parsen.
- **Akzeptanzkriterien:**
  - AK1: GEGEBEN ein Modell ohne native Tool-Unterstützung, WENN eine Anfrage `tools` enthält, DANN erhält das Modell eine Anweisung mit den Tool-Definitionen und einem festen Aufrufformat.
  - AK2: WENN das Modell in diesem Format antwortet, DANN liefert der Server den Aufruf wie in OAI-020 AK1.
  - AK3: WENN die Modellinformation abgefragt wird, DANN ist ersichtlich, ob das Modell native Tool-Unterstützung hat.
- **Quelle:** https://lmstudio.ai/docs/developer/openai-compat/tools

### OAI-022 — Streaming von Tool-Aufrufen
- **Priorität:** SOLL  ·  **Engine-Bezug:** neutral  ·  **Status:** Entwurf
- **Anforderung:** WENN gestreamt wird und das Modell Tools aufruft, MUSS der Server die Aufrufe als `delta.tool_calls` in Teilstücken liefern.
- **Akzeptanzkriterien:**
  - AK1: WENN ein Aufruf beginnt, DANN trägt der erste Chunk `index`, `id`, `type` und `function.name`; folgende Chunks tragen Teilstücke von `function.arguments`.
  - AK2: WENN die Teilstücke eines `index` verkettet werden, DANN ergeben sie gültiges JSON.
  - AK3: WENN das Modell mehrere Tools in einer Antwort aufruft, DANN sind sie über `index` unterscheidbar.
- **Quelle:** https://lmstudio.ai/docs/developer/openai-compat/tools · https://lmstudio.ai/docs/developer/api-changelog

### OAI-023 — Steuerung der Tool-Wahl
- **Priorität:** SOLL  ·  **Engine-Bezug:** neutral  ·  **Status:** Entwurf
- **Anforderung:** `POST /v1/chat/completions` MUSS `tool_choice` mit den Werten `none`, `auto` und `required` auswerten.
- **Akzeptanzkriterien:**
  - AK1: GEGEBEN `tool_choice: "none"`, DANN enthält die Antwort keinen Tool-Aufruf.
  - AK2: GEGEBEN `tool_choice: "required"`, DANN enthält die Antwort mindestens einen Tool-Aufruf.
- **Details:** `required` in der Referenz nur unter llama.cpp.
- **Quelle:** https://lmstudio.ai/blog/lmstudio-v0.3.15

### OAI-024 — Bilder in Tool-Ergebnissen
- **Priorität:** KANN  ·  **Engine-Bezug:** neutral  ·  **Status:** Entwurf
- **Anforderung:** Der Server MUSS Tool-Ergebnisse annehmen, die Bilder enthalten, und diese einem bildfähigen Modell übergeben.
- **Akzeptanzkriterien:**
  - AK1: GEGEBEN ein bildfähiges Modell, WENN eine Tool-Nachricht ein Bild enthält, DANN bezieht die Folgeantwort das Bild ein.
- **Details:** Seit 0.4.22; gilt auch für `/v1/responses` und `/v1/messages`.
- **Quelle:** https://lmstudio.ai/changelog/lmstudio-v0.4.22

## Completions und Embeddings

### OAI-030 — Textvervollständigung
- **Priorität:** SOLL  ·  **Engine-Bezug:** neutral  ·  **Status:** Entwurf
- **Anforderung:** `POST /v1/completions` MUSS einen Prompt ohne Anwendung eines Prompt-Templates vervollständigen.
- **Akzeptanzkriterien:**
  - AK1: WENN `model` und `prompt` übergeben werden, DANN enthält die Antwort `choices[0].text`.
  - AK2: Der an das Modell übergebene Prompt ist exakt der übergebene String.
  - AK3: `stream`, `max_tokens`, `temperature` und `stop` wirken wie bei Chat-Vervollständigungen.
- **Quelle:** https://lmstudio.ai/docs/developer/openai-compat/completions

### OAI-031 — Embeddings
- **Priorität:** MUSS  ·  **Engine-Bezug:** neutral  ·  **Status:** Entwurf
- **Anforderung:** `POST /v1/embeddings` MUSS zu einem Text oder einer Liste von Texten Embedding-Vektoren im OpenAI-Format liefern.
- **Akzeptanzkriterien:**
  - AK1: WENN `input` ein String ist, DANN enthält `data` genau einen Eintrag mit `embedding` und `index: 0`.
  - AK2: WENN `input` eine Liste ist, DANN enthält `data` je Element einen Eintrag in gleicher Reihenfolge.
  - AK3: Die Antwort enthält `usage.prompt_tokens` und `usage.total_tokens`.
  - AK4: FALLS `model` kein Embedding-Modell ist, DANN antwortet der Server mit einem Fehler.
- **Details:** `encoding_format` und `dimensions` *(unbestätigt)*.
- **Quelle:** https://lmstudio.ai/docs/developer/openai-compat/embeddings

## Responses API

### OAI-040 — Responses-Endpunkt
- **Priorität:** SOLL  ·  **Engine-Bezug:** neutral  ·  **Status:** Entwurf
- **Anforderung:** `POST /v1/responses` MUSS Anfragen gemäß der Open-Responses-Spezifikation bearbeiten.
- **Akzeptanzkriterien:**
  - AK1: WENN `model` und `input` (String oder Elementliste) übergeben werden, DANN enthält die Antwort eine `id`, die Ausgabeelemente und `usage`.
  - AK2: `usage` enthält `input_tokens`, `output_tokens`, `total_tokens`, `input_tokens_details.cached_tokens` und `output_tokens_details.reasoning_tokens`.
  - AK3: WENN eine Nachricht die Rolle `developer` hat, DANN wird sie wie `system` behandelt.
  - AK4: WENN `reasoning.effort` gesetzt ist, DANN wird die Reasoning-Stufe entsprechend gewählt.
- **Details:** Seit 0.3.29; Open-Responses-konform seit 0.3.39.
- **Quelle:** https://lmstudio.ai/docs/developer/openai-compat/responses · https://lmstudio.ai/blog/openresponses

### OAI-041 — Zustandsbehaftete Fortsetzung
- **Priorität:** SOLL  ·  **Engine-Bezug:** neutral  ·  **Status:** Entwurf
- **Anforderung:** WENN `previous_response_id` gesetzt ist, MUSS der Server den Verlauf der benannten Antwort als Kontext verwenden.
- **Akzeptanzkriterien:**
  - AK1: GEGEBEN eine Antwort mit `id` X, WENN eine Folgeanfrage `previous_response_id: X` und nur die neue Eingabe sendet, DANN bezieht sich die Antwort auf den bisherigen Verlauf.
  - AK2: WENN so fortgesetzt wird, DANN wird der bereits verarbeitete Verlauf aus dem Cache bedient und `cached_tokens` ist größer null.
  - AK3: FALLS die ID unbekannt ist, DANN antwortet der Server mit dem Fehler `previous_response_not_found`.
- **Abhängigkeiten:** LOAD-042
- **Quelle:** https://lmstudio.ai/blog/lmstudio-v0.3.29

### OAI-042 — Streaming der Responses API
- **Priorität:** SOLL  ·  **Engine-Bezug:** neutral  ·  **Status:** Entwurf
- **Anforderung:** WENN `stream: true` gesetzt ist, MUSS `/v1/responses` typisierte Server-Sent Events liefern.
- **Akzeptanzkriterien:**
  - AK1: WENN gestreamt wird, DANN beginnt der Stream mit `response.created`, liefert Text als `response.output_text.delta` und endet mit `response.completed`.
- **Quelle:** https://lmstudio.ai/docs/developer/openai-compat/responses

### OAI-043 — Tools in der Responses API
- **Priorität:** SOLL  ·  **Engine-Bezug:** neutral  ·  **Status:** Entwurf
- **Anforderung:** `/v1/responses` MUSS sowohl vom Client definierte Funktions-Tools als auch serverseitig ausgeführte entfernte MCP-Server annehmen.
- **Akzeptanzkriterien:**
  - AK1: WENN ein Funktions-Tool definiert ist und das Modell es aufruft, DANN liefert die Antwort den Aufruf zur Ausführung durch den Client.
  - AK2: GEGEBEN freigeschaltete MCP-Nutzung je Anfrage, WENN `tools` einen Eintrag `{type: "mcp", server_label, server_url, allowed_tools}` enthält, DANN führt der Server dessen Tools selbst aus und liefert Aufruf und Ergebnis in der Antwort.
  - AK3: WENN ein nicht unterstützter Tool-Typ übergeben wird, DANN wird er ignoriert und die Anfrage dennoch bearbeitet.
- **Abhängigkeiten:** SRV-012
- **Quelle:** https://lmstudio.ai/blog/lmstudio-v0.3.29 · https://lmstudio.ai/changelog/lmstudio-v0.4.15

### OAI-044 — Bildeingabe und Log-Wahrscheinlichkeiten
- **Priorität:** KANN  ·  **Engine-Bezug:** neutral  ·  **Status:** Entwurf
- **Anforderung:** `/v1/responses` MUSS Bilder als `input_image` annehmen und auf Anforderung Log-Wahrscheinlichkeiten der Ausgabetokens liefern.
- **Akzeptanzkriterien:**
  - AK1: WENN ein `input_image` mit Base64-Daten oder entfernter URL übergeben wird, DANN bezieht ein bildfähiges Modell es ein.
  - AK2: WENN `include: ["message.output_text.logprobs"]` und `top_logprobs: n` gesetzt sind, DANN enthält die Antwort je Token die n wahrscheinlichsten Alternativen.
- **Quelle:** https://lmstudio.ai/changelog/lmstudio-v0.3.39
