# 11 — Native REST-API

Präfix `API`. Die produkteigene REST-API unter `/api/v1` (seit 0.4.0) für zustandsbehaftete Chats, serverseitige Tools und Modellverwaltung. Die Vorgänger-API `/api/v0` ist als Altbestand erfasst.

Quellenbasis: <https://lmstudio.ai/docs/developer/rest> und Unterseiten. Feldnamen sind vor dem Einfrieren in einer Spec an der Quelle gegenzuprüfen (siehe `00-kontext-und-glossar.md`).

## Abgrenzung der API-Familien

Die Referenz dokumentiert folgende Unterschiede; sie sind als Anforderung an die jeweilige Familie zu lesen.

| Fähigkeit | `/api/v1/chat` | `/v1/responses` | `/v1/chat/completions` | `/v1/messages` |
|---|---|---|---|---|
| Streaming | ja | ja | ja | ja |
| Zustandsbehafteter Chat | ja | ja | nein | nein |
| Entfernte MCP-Server | ja | ja | nein | nein |
| MCP-Server aus Konfigurationsdatei | ja | ja | nein | nein |
| Vom Client definierte Tools | nein | ja | ja | ja |
| Assistentennachrichten in der Anfrage | nein | ja | ja | ja |
| Ereignisse zum Modell-Laden | ja | nein | nein | nein |
| Ereignisse zur Prompt-Verarbeitung | ja | nein | nein | nein |
| Kontextlänge in der Anfrage | ja | nein | nein | nein |

## Chat

### API-001 — Chat-Endpunkt
- **Priorität:** MUSS  ·  **Engine-Bezug:** neutral  ·  **Status:** Entwurf
- **Anforderung:** `POST /api/v1/chat` MUSS zu einer Eingabe eine Modellantwort mit strukturierter Ausgabeliste und Leistungsdaten liefern.
- **Akzeptanzkriterien:**
  - AK1: WENN `model` und `input` (String) übergeben werden, DANN enthält die Antwort `model_instance_id`, `output[]` und `stats`.
  - AK2: `output[]` besteht aus typisierten Elementen: `message`, `reasoning`, `tool_call`, `invalid_tool_call`.
  - AK3: `stats` enthält `input_tokens`, `total_output_tokens`, `reasoning_output_tokens`, `tokens_per_second` und `time_to_first_token_seconds`.
  - AK4: WENN das Modell für die Anfrage geladen wurde, DANN enthält `stats` zusätzlich `model_load_time_seconds`.
  - AK5: FALLS `model` oder `input` fehlt, DANN antwortet der Server mit `invalid_request`.
- **Quelle:** https://lmstudio.ai/docs/developer/rest/chat

### API-002 — Parameter der Chat-Anfrage
- **Priorität:** MUSS  ·  **Engine-Bezug:** neutral  ·  **Status:** Entwurf
- **Anforderung:** `POST /api/v1/chat` MUSS Systemprompt, Sampling-Parameter, Ausgabelimit und Kontextlänge je Anfrage annehmen.
- **Akzeptanzkriterien:**
  - AK1: WENN `system_prompt` gesetzt ist, DANN gilt er für diese Anfrage.
  - AK2: WENN `temperature`, `top_p`, `top_k`, `min_p`, `repeat_penalty` oder `max_output_tokens` gesetzt sind, DANN wirken sie auf die Erzeugung.
  - AK3: WENN `context_length` gesetzt ist und das Modell durch die Anfrage geladen wird, DANN wird es mit dieser Kontextlänge geladen.
  - AK4: FALLS ein Wert außerhalb seines Bereichs liegt, DANN antwortet der Server mit `invalid_request` und nennt den Parameter.
- **Quelle:** https://lmstudio.ai/docs/developer/rest/chat

### API-003 — Bildeingabe
- **Priorität:** SOLL  ·  **Engine-Bezug:** neutral  ·  **Status:** Entwurf
- **Anforderung:** `POST /api/v1/chat` MUSS `input` als Liste aus Text- und Bildelementen annehmen.
- **Akzeptanzkriterien:**
  - AK1: WENN `input` Elemente `{type: "text", content}` und `{type: "image", data_url}` enthält, DANN bezieht ein bildfähiges Modell das Bild ein.
  - AK2: FALLS die Daten-URL kein gültiges Bild ist, DANN antwortet der Server mit einem Fehler, ohne ein Modell zu laden.
- **Quelle:** https://lmstudio.ai/docs/developer/rest/chat · https://lmstudio.ai/blog/0.4.0

### API-004 — Zustandsbehaftete Chats
- **Priorität:** MUSS  ·  **Engine-Bezug:** neutral  ·  **Status:** Entwurf
- **Anforderung:** Der Server MUSS Chat-Antworten standardmäßig speichern und über eine Antwort-ID fortsetzbar machen.
- **Akzeptanzkriterien:**
  - AK1: GEGEBEN die Standardeinstellung, DANN enthält die Antwort eine `response_id` mit Präfix `resp_`.
  - AK2: WENN eine Folgeanfrage `previous_response_id` trägt, DANN wird der gespeicherte Verlauf als Kontext verwendet; der Client sendet nur die neue Eingabe.
  - AK3: WENN zwei Folgeanfragen dieselbe ältere `previous_response_id` tragen, DANN entstehen zwei unabhängige Zweige.
  - AK4: WENN `store: false` gesetzt ist, DANN enthält die Antwort keine `response_id` und es wird nichts gespeichert.
  - AK5: FALLS `previous_response_id` unbekannt ist oder nicht mit `resp_` beginnt, DANN antwortet der Server mit einem Fehler.
- **Details:** Aufbewahrungsdauer, Fortbestand über Neustarts und Löschung *(unbestätigt)* — in der Spec festzulegen.
- **Quelle:** https://lmstudio.ai/docs/developer/rest/stateful-chats

### API-005 — Reasoning-Steuerung
- **Priorität:** SOLL  ·  **Engine-Bezug:** neutral  ·  **Status:** Entwurf
- **Anforderung:** `POST /api/v1/chat` MUSS über den Parameter `reasoning` die Reasoning-Stufe wählbar machen.
- **Akzeptanzkriterien:**
  - AK1: WENN `reasoning` einen für das Modell zulässigen Wert aus `off`, `on`, `low`, `medium`, `high` hat, DANN wird entsprechend erzeugt.
  - AK2: FALLS der Wert für das Modell nicht zulässig ist, DANN antwortet der Server mit einem Fehler.
  - AK3: WENN `reasoning` fehlt, DANN gilt der Standard des Modells.
  - AK4: WENN Reasoning erzeugt wird, DANN erscheint es als `reasoning`-Element in `output[]`, getrennt vom `message`-Element.
- **Abhängigkeiten:** INF-031
- **Quelle:** https://lmstudio.ai/docs/developer/rest/chat

### API-006 — Streaming-Ereignisse
- **Priorität:** MUSS  ·  **Engine-Bezug:** neutral  ·  **Status:** Entwurf
- **Anforderung:** WENN `stream: true` gesetzt ist, MUSS `/api/v1/chat` den Ablauf als Folge benannter Server-Sent Events liefern, die jede Phase der Bearbeitung abbilden.
- **Akzeptanzkriterien:**
  - AK1: Der Stream beginnt mit `chat.start` und endet mit `chat.end`; `chat.end` trägt in `result` den vollständigen Antwortkörper der nicht gestreamten Variante.
  - AK2: WENN das Modell für die Anfrage geladen wird, DANN erscheinen `model_load.start`, mindestens ein `model_load.progress` (0–1) und `model_load.end` mit Ladezeit.
  - AK3: SOLANGE der Prompt verarbeitet wird, erscheinen `prompt_processing.start`, `prompt_processing.progress` (0–1) und `prompt_processing.end`.
  - AK4: Reasoning erscheint als `reasoning.start`, `reasoning.delta`, `reasoning.end`; Antworttext als `message.start`, `message.delta`, `message.end`.
  - AK5: Tool-Aufrufe erscheinen als `tool_call.start`, `tool_call.arguments` und `tool_call.success` bzw. `tool_call.failure`.
  - AK6: FALLS ein Fehler auftritt, DANN erscheint ein `error`-Ereignis mit `type` und `message` und der Stream wird bis `chat.end` fortgeführt.
  - AK7: Jedes Ereignis hat die Form `event: <typ>` gefolgt von `data: <json>`, wobei das JSON ein Feld `type` gleichen Werts enthält.
- **Quelle:** https://lmstudio.ai/docs/developer/rest/streaming-events

## Serverseitige Tools

### API-010 — Ausführung von Tools durch den Server
- **Priorität:** SOLL  ·  **Engine-Bezug:** neutral  ·  **Status:** Entwurf
- **Anforderung:** WENN eine Anfrage an `/api/v1/chat` Integrationen benennt, MUSS der Server die vom Modell angeforderten Tools selbst ausführen und so lange fortfahren, bis das Modell eine Antwort ohne Tool-Aufruf liefert.
- **Akzeptanzkriterien:**
  - AK1: WENN das Modell ein Tool anfordert, DANN erscheint in `output[]` ein `tool_call`-Element mit `tool`, `arguments`, `output` und `provider_info`.
  - AK2: FALLS das Modell ein unbekanntes Tool oder ungültige Argumente liefert, DANN erscheint ein `invalid_tool_call`-Element mit Grund.
  - AK3: Vom Client definierte Tools werden an diesem Endpunkt nicht angenommen.
- **Quelle:** https://lmstudio.ai/docs/developer/core/mcp · https://lmstudio.ai/docs/developer/rest/chat

### API-011 — Konfigurierte MCP-Server per Anfrage nutzen
- **Priorität:** SOLL  ·  **Engine-Bezug:** neutral  ·  **Status:** Entwurf
- **Anforderung:** `integrations` MUSS in der Konfigurationsdatei eingetragene MCP-Server per Bezeichner referenzieren können.
- **Akzeptanzkriterien:**
  - AK1: GEGEBEN die Freischaltung nach SRV-012, WENN `integrations` den Eintrag `"mcp/<name>"` oder `{type: "plugin", id: "mcp/<name>"}` enthält, DANN stehen dem Modell die Tools dieses Servers zur Verfügung.
  - AK2: WENN `allowed_tools` angegeben ist, DANN stehen nur die benannten Tools zur Verfügung; ohne Angabe alle.
  - AK3: FALLS der Server nicht erreichbar ist, DANN wird `mcp_connection_error` bzw. `plugin_connection_error` gemeldet.
- **Abhängigkeiten:** SRV-012, MCP-002
- **Quelle:** https://lmstudio.ai/docs/developer/core/mcp

### API-012 — Entfernte MCP-Server je Anfrage
- **Priorität:** SOLL  ·  **Engine-Bezug:** neutral  ·  **Status:** Entwurf
- **Anforderung:** `integrations` MUSS einen entfernten MCP-Server annehmen, der nur für diese Anfrage gilt.
- **Akzeptanzkriterien:**
  - AK1: GEGEBEN die Freischaltung nach SRV-012, WENN `integrations` den Eintrag `{type: "ephemeral_mcp", server_label, server_url}` enthält, DANN verbindet sich der Server für diese Anfrage mit der URL und stellt deren Tools bereit.
  - AK2: WENN `headers` angegeben sind, DANN werden sie an den MCP-Server gesendet.
  - AK3: WENN die Anfrage beendet ist, DANN besteht keine Verbindung zum MCP-Server mehr und er ist nicht dauerhaft konfiguriert.
- **Abhängigkeiten:** SRV-012
- **Quelle:** https://lmstudio.ai/docs/developer/core/mcp

## Modellverwaltung

### API-020 — Modelle auflisten
- **Priorität:** MUSS  ·  **Engine-Bezug:** neutral  ·  **Status:** Entwurf
- **Anforderung:** `GET /api/v1/models` MUSS alle lokal vorhandenen Modelle mit Metadaten, Fähigkeiten und geladenen Instanzen liefern.
- **Akzeptanzkriterien:**
  - AK1: Jeder Eintrag enthält `type` (`llm`, `embedding`), `publisher`, `key`, `display_name`, `architecture`, `quantization`, `size_bytes`, `params_string`, `max_context_length` und `format`.
  - AK2: `capabilities` enthält `vision`, `trained_for_tool_use` und, sofern zutreffend, `reasoning` mit `allowed_options` und `default`.
  - AK3: `loaded_instances[]` enthält je geladener Instanz `id` und die wirksame Ladekonfiguration mit mindestens `context_length`.
  - AK4: WO mehrere Varianten vorliegen, enthält der Eintrag `variants[]` und `selected_variant`.
- **Quelle:** https://lmstudio.ai/docs/developer/rest/list · https://lmstudio.ai/changelog/lmstudio-v0.4.8

### API-021 — Modell laden
- **Priorität:** MUSS  ·  **Engine-Bezug:** neutral  ·  **Status:** Entwurf
- **Anforderung:** `POST /api/v1/models/load` MUSS ein Modell mit angegebener Konfiguration laden und die Instanz-ID liefern.
- **Akzeptanzkriterien:**
  - AK1: WENN `model` übergeben wird, DANN antwortet der Server nach Abschluss mit `instance_id`, `type`, `load_time_seconds` und `status: "loaded"`.
  - AK2: WENN `context_length` oder `parallel` gesetzt ist, DANN gilt der Wert für die Instanz.
  - AK3: WENN `echo_load_config: true` gesetzt ist, DANN enthält die Antwort die tatsächlich angewendete Konfiguration; engine-spezifische Felder erscheinen nur für die passende Engine.
  - AK4: FALLS das Modell nicht existiert, DANN antwortet der Server mit `model_not_found`.
- **Details:** Engine-spezifische Felder der Referenz: `eval_batch_size`, `flash_attention`, `num_experts`, `offload_kv_cache_to_gpu` (llama.cpp). TTL, GPU-Anteil und eigener Bezeichner an diesem Endpunkt *(unbestätigt)*.
- **Abhängigkeiten:** LOAD-002, LOAD-040
- **Quelle:** https://lmstudio.ai/docs/developer/rest/load · https://lmstudio.ai/changelog/lmstudio-v0.4.7

### API-022 — Modell entladen
- **Priorität:** MUSS  ·  **Engine-Bezug:** neutral  ·  **Status:** Entwurf
- **Anforderung:** `POST /api/v1/models/unload` MUSS die benannte Instanz entladen.
- **Akzeptanzkriterien:**
  - AK1: WENN `instance_id` einer geladenen Instanz übergeben wird, DANN wird sie entladen und die Antwort enthält die `instance_id`.
  - AK2: FALLS die Instanz nicht existiert, DANN antwortet der Server mit einem Fehler.
- **Quelle:** https://lmstudio.ai/docs/developer/rest/unload

### API-030 — Modell herunterladen
- **Priorität:** SOLL  ·  **Engine-Bezug:** neutral  ·  **Status:** Entwurf
- **Anforderung:** `POST /api/v1/models/download` MUSS den Download eines Modells als Hintergrundauftrag starten.
- **Akzeptanzkriterien:**
  - AK1: WENN `model` als Katalogbezeichner oder Repository-URL übergeben wird, DANN antwortet der Server sofort mit `job_id` und `status: "downloading"`.
  - AK2: WENN das Modell bereits vorhanden ist, DANN ist `status` gleich `already_downloaded` und es gibt keine `job_id`.
  - AK3: WENN bei einer Repository-URL `quantization` angegeben ist, DANN wird diese Variante geladen.
- **Abhängigkeiten:** DISC-006
- **Quelle:** https://lmstudio.ai/docs/developer/rest/download

### API-031 — Downloadstatus
- **Priorität:** SOLL  ·  **Engine-Bezug:** neutral  ·  **Status:** Entwurf
- **Anforderung:** `GET /api/v1/models/download/status/:job_id` MUSS den Stand eines Downloadauftrags liefern.
- **Akzeptanzkriterien:**
  - AK1: Die Antwort enthält `job_id`, `status` (`downloading`, `paused`, `completed`, `failed`), `total_size_bytes` und `downloaded_bytes`.
  - AK2: SOLANGE der Download läuft, enthält sie `bytes_per_second` und `estimated_completion`.
  - AK3: WENN der Download abgeschlossen ist, DANN enthält sie `completed_at` als ISO-8601-Zeitstempel.
  - AK4: FALLS die `job_id` unbekannt ist, DANN antwortet der Server mit `job_not_found`.
- **Quelle:** https://lmstudio.ai/docs/developer/rest/download-status

## Altbestand

### API-040 — Vorgänger-API v0
- **Priorität:** KANN  ·  **Engine-Bezug:** neutral  ·  **Status:** Entwurf
- **Anforderung:** Der Server MUSS die Endpunkte der Vorgänger-API unter `/api/v0` weiter bedienen.
- **Akzeptanzkriterien:**
  - AK1: `GET /api/v0/models` und `GET /api/v0/models/{model}` liefern je Modell `id`, `type`, `publisher`, `arch`, `compatibility_type`, `quantization`, `state` (`loaded`/`not-loaded`) und `max_context_length`.
  - AK2: `POST /api/v0/chat/completions`, `/completions` und `/embeddings` nehmen Anfragen im OpenAI-Format an.
  - AK3: Antworten der Inferenzendpunkte enthalten zusätzlich `stats` (`tokens_per_second`, `time_to_first_token`, `generation_time`, `stop_reason`), `model_info` (`arch`, `quant`, `format`, `context_length`) und `runtime` (`name`, `version`, `supported_formats`).
- **Details:** Für neue Projekte wird in der Referenz v1 empfohlen.
- **Quelle:** https://lmstudio.ai/docs/developer/rest/endpoints
