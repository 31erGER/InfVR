# 14 — Client-SDKs

Präfix `SDK`. Referenz sind `@lmstudio/sdk` (TypeScript, gesichtet: 2.1.0) und `lmstudio` (Python, gesichtet: 1.6.0b1, Python ≥ 3.10). Methodennamen in den Details sind die der Referenz und dienen der Zuordnung; die eigene API-Gestaltung ist eine Spec-Entscheidung.

Quellenbasis: <https://lmstudio.ai/docs/typescript>, <https://lmstudio.ai/docs/python> sowie die Repositories `lmstudio-ai/lmstudio-js` und `lmstudio-ai/lmstudio-python`. Angaben, die nur im Quellcode belegt sind, tragen den Vermerk *(nur Quellcode)*.

## Installation, Verbindung, Authentifizierung

### SDK-001 — SDKs für TypeScript und Python
- **Priorität:** SOLL  ·  **Engine-Bezug:** neutral  ·  **Status:** Entwurf
- **Anforderung:** Das System MUSS je ein Client-SDK für TypeScript/JavaScript und für Python bereitstellen, das über die jeweilige Standard-Paketverwaltung installierbar ist.
- **Akzeptanzkriterien:**
  - AK1: WENN das TypeScript-Paket per npm installiert wird, DANN lässt es sich in Node-kompatiblen Laufzeiten und im Browser importieren.
  - AK2: WENN das Python-Paket per pip installiert wird, DANN lässt es sich unter Python ≥ 3.10 importieren.
- **Quelle:** https://lmstudio.ai/docs/typescript · https://lmstudio.ai/docs/python

### SDK-002 — Automatisches Auffinden der lokalen Instanz
- **Priorität:** SOLL  ·  **Engine-Bezug:** neutral  ·  **Status:** Entwurf
- **Anforderung:** WENN ein Client ohne Adresse erzeugt wird, MUSS das SDK eine lokal laufende Instanz des Systems selbst finden und sich mit ihr verbinden.
- **Akzeptanzkriterien:**
  - AK1: GEGEBEN eine lokal laufende Instanz, WENN ein Client ohne Parameter erzeugt wird, DANN sind Aufrufe ohne weitere Konfiguration erfolgreich.
  - AK2: FALLS keine Instanz erreichbar ist, DANN meldet das SDK einen eindeutigen Verbindungsfehler.
- **Quelle:** https://lmstudio.ai/docs/python/getting-started/project-setup

### SDK-003 — Explizite Serveradresse
- **Priorität:** SOLL  ·  **Engine-Bezug:** neutral  ·  **Status:** Entwurf
- **Anforderung:** Das SDK MUSS die Verbindung zu einer explizit angegebenen Adresse (Host und Port) erlauben.
- **Akzeptanzkriterien:**
  - AK1: WENN ein Client mit `host:port` einer entfernten Instanz erzeugt wird, DANN gehen alle Aufrufe an diese Instanz.
  - AK2: WENN die Adresse vorab geprüft wird, DANN liefert das SDK einen Wahrheitswert, ob dort eine kompatible Instanz antwortet.
- **Details:** TS: `baseUrl` als `ws://`/`wss://`. Python: `Client("host:port")`, `configure_default_client(...)`, `Client.is_valid_api_host(...)`.
- **Quelle:** https://lmstudio.ai/docs/python/getting-started/project-setup

### SDK-004 — Authentifizierung per API-Token
- **Priorität:** SOLL  ·  **Engine-Bezug:** neutral  ·  **Status:** Entwurf
- **Anforderung:** WO der Server Authentifizierung verlangt, MUSS das SDK ein API-Token aus einem Konstruktorparameter oder aus einer Umgebungsvariable verwenden.
- **Akzeptanzkriterien:**
  - AK1: GEGEBEN ein Server mit aktivierter Authentifizierung und eine gesetzte Umgebungsvariable mit gültigem Token, WENN ein Client ohne Token-Parameter erzeugt wird, DANN sind Aufrufe erfolgreich.
  - AK2: FALLS das Token fehlt oder ungültig ist, DANN schlägt der Aufruf mit einem Authentifizierungsfehler fehl.
- **Details:** Umgebungsvariable der Referenz: `LM_API_TOKEN`. Eingeführt mit 0.4.0.
- **Abhängigkeiten:** SRV-010
- **Quelle:** https://lmstudio.ai/docs/developer/core/authentication

### SDK-005 — Synchrone und asynchrone Nutzung (Python)
- **Priorität:** KANN  ·  **Engine-Bezug:** neutral  ·  **Status:** Entwurf
- **Anforderung:** Das Python-SDK MUSS eine synchrone und eine asynchrone API mit gleichem Funktionsumfang anbieten.
- **Akzeptanzkriterien:**
  - AK1: WENN dieselbe Operation über die synchrone und die asynchrone API ausgeführt wird, DANN liefern beide ein gleichwertiges Ergebnis.
  - AK2: GEGEBEN die synchrone API, WENN der Server 60 s lang nicht antwortet, DANN bricht der Aufruf mit einem Timeout-Fehler ab; das Timeout ist einstellbar und abschaltbar.
- **Details:** Drei Stile in der Referenz: Komfortfunktionen mit Standard-Client, `with Client()`, `async with AsyncClient()`.
- **Quelle:** https://lmstudio.ai/docs/python

## Vorhersage

### SDK-010 — Chat-Antwort erzeugen
- **Priorität:** MUSS  ·  **Engine-Bezug:** neutral  ·  **Status:** Entwurf
- **Anforderung:** Das SDK MUSS zu einem Chat-Verlauf eine Modellantwort erzeugen.
- **Akzeptanzkriterien:**
  - AK1: GEGEBEN ein Modell-Handle, WENN `respond(chat)` aufgerufen wird, DANN liefert das Ergebnis den Antworttext, Statistiken und Modellinformationen.
  - AK2: WENN der Chat als einfacher String, als Nachrichtenliste oder als Chat-Objekt übergeben wird, DANN werden alle drei Formen akzeptiert.
- **Details:** Chat-Objekt mit Hilfsmethoden zum Anhängen von System-, Benutzer- und Assistentennachrichten.
- **Quelle:** https://lmstudio.ai/docs/typescript/llm-prediction/chat-completion · https://lmstudio.ai/docs/typescript/llm-prediction/working-with-chats

### SDK-011 — Textvervollständigung
- **Priorität:** SOLL  ·  **Engine-Bezug:** neutral  ·  **Status:** Entwurf
- **Anforderung:** Das SDK MUSS einen rohen Prompt ohne Anwendung des Chat-Templates vervollständigen können.
- **Akzeptanzkriterien:**
  - AK1: WENN `complete(prompt)` aufgerufen wird, DANN wird der Prompt unverändert an das Modell gegeben und die Fortsetzung zurückgeliefert.
- **Quelle:** https://lmstudio.ai/docs/typescript/llm-prediction/completion

### SDK-012 — Streaming von Fragmenten
- **Priorität:** MUSS  ·  **Engine-Bezug:** neutral  ·  **Status:** Entwurf
- **Anforderung:** Das SDK MUSS die Antwort während der Erzeugung fragmentweise liefern.
- **Akzeptanzkriterien:**
  - AK1: WENN über eine laufende Vorhersage iteriert wird, DANN wird jedes Fragment geliefert, bevor die Erzeugung abgeschlossen ist.
  - AK2: WENN die Iteration endet, DANN ist das vollständige Ergebnis mit Statistiken abrufbar.
  - AK3: WENN ein Fragment zu einem Reasoning-Abschnitt gehört, DANN ist dies am Fragment erkennbar.
- **Details:** Fragmentfelder der Referenz: `content`, `tokensCount`, `containsDrafted`, `reasoningType` (`none|reasoning|reasoningStartTag|reasoningEndTag`), `isStructural`.
- **Quelle:** https://lmstudio.ai/docs/typescript/llm-prediction/chat-completion

### SDK-013 — Fortschritts- und Ereignis-Callbacks
- **Priorität:** SOLL  ·  **Engine-Bezug:** neutral  ·  **Status:** Entwurf
- **Anforderung:** Das SDK MUSS Callbacks für den Fortschritt der Prompt-Verarbeitung, das erste Token, jedes Fragment und jede fertige Nachricht anbieten.
- **Akzeptanzkriterien:**
  - AK1: WENN ein Callback für die Prompt-Verarbeitung registriert ist, DANN wird er mit Werten zwischen 0 und 1 aufgerufen, bevor das erste Token erscheint.
  - AK2: WENN ein Callback für das erste Token registriert ist, DANN wird er genau einmal je Vorhersage aufgerufen.
- **Quelle:** https://lmstudio.ai/docs/python/llm-prediction/chat-completion

### SDK-014 — Abbruch einer Vorhersage
- **Priorität:** MUSS  ·  **Engine-Bezug:** neutral  ·  **Status:** Entwurf
- **Anforderung:** Das SDK MUSS eine laufende Vorhersage abbrechen können.
- **Akzeptanzkriterien:**
  - AK1: WENN `cancel()` auf einer laufenden Vorhersage aufgerufen wird, DANN stoppt der Server die Erzeugung und das Ergebnis enthält den bis dahin erzeugten Text.
  - AK2: WENN eine Vorhersage abgebrochen wurde, DANN ist der Stoppgrund in den Statistiken `userStopped`.
- **Details:** TS zusätzlich über `AbortSignal`.
- **Quelle:** https://lmstudio.ai/docs/typescript/llm-prediction/cancelling-predictions

### SDK-015 — Vorhersagestatistiken
- **Priorität:** MUSS  ·  **Engine-Bezug:** neutral  ·  **Status:** Entwurf
- **Anforderung:** Das SDK MUSS zu jeder abgeschlossenen Vorhersage Leistungs- und Zählwerte liefern.
- **Akzeptanzkriterien:**
  - AK1: WENN eine Vorhersage endet, DANN enthält das Ergebnis Stoppgrund, Tokens pro Sekunde, Zeit bis zum ersten Token, Gesamtdauer sowie Prompt-, Ausgabe- und Gesamt-Tokenzahl.
  - AK2: WENN ein Draft-Modell verwendet wurde, DANN enthält das Ergebnis zusätzlich die Zahl akzeptierter und verworfener Draft-Tokens.
- **Details:** Stoppgründe: `userStopped`, `modelUnloaded`, `failed`, `eosFound`, `stopStringFound`, `toolCalls`, `maxPredictedTokensReached`, `contextLengthReached`.
- **Quelle:** https://github.com/lmstudio-ai/lmstudio-js/blob/main/packages/lms-shared-types/src/llm/LLMPredictionStats.ts

### SDK-016 — Vorhersagekonfiguration je Aufruf
- **Priorität:** MUSS  ·  **Engine-Bezug:** neutral  ·  **Status:** Entwurf
- **Anforderung:** Das SDK MUSS alle Inferenzparameter je Aufruf überschreibbar machen.
- **Akzeptanzkriterien:**
  - AK1: WENN `temperature`, `maxTokens` oder `stopStrings` im Aufruf gesetzt sind, DANN gelten diese Werte nur für diesen Aufruf.
  - AK2: WENN ein Parameter nicht gesetzt ist, DANN gilt der Standardwert des Modells bzw. des Servers.
- **Details:** Felder der Referenz: `maxTokens`, `temperature`, `topKSampling`, `topPSampling`, `minPSampling`, `repeatPenalty`, `presencePenalty`, `stopStrings`, `toolCallStopStrings`, `contextOverflowPolicy` (`stopAtLimit|truncateMiddle|rollingWindow`), `structured`, `xtcProbability`, `xtcThreshold`, `cpuThreads`, `draftModel`, `enableThinking`, `reasoningBudget`, `reasoningParsing`, `toolChoice`.
- **Abhängigkeiten:** INF-001
- **Quelle:** https://lmstudio.ai/docs/typescript/api-reference/llm-prediction-config-input

### SDK-017 — Preset je Aufruf
- **Priorität:** KANN  ·  **Engine-Bezug:** neutral  ·  **Status:** Entwurf
- **Anforderung:** Das SDK MUSS ein gespeichertes Preset per Name auf einen Aufruf anwenden können.
- **Akzeptanzkriterien:**
  - AK1: GEGEBEN ein gespeichertes Preset, WENN es im Aufruf benannt wird, DANN gelten dessen Parameter, sofern sie im Aufruf nicht explizit überschrieben sind.
- **Abhängigkeiten:** PRE-001
- **Quelle:** https://github.com/lmstudio-ai/lmstudio-js/blob/main/packages/lms-client/src/llm/LLMDynamicHandle.ts *(nur Quellcode)*

### SDK-018 — Strukturierte Ausgabe
- **Priorität:** MUSS  ·  **Engine-Bezug:** neutral  ·  **Status:** Entwurf
- **Anforderung:** WENN ein Schema übergeben wird, MUSS das SDK eine Antwort liefern, die diesem Schema entspricht, und sie geparst bereitstellen.
- **Akzeptanzkriterien:**
  - AK1: GEGEBEN ein JSON-Schema, WENN `respond` damit aufgerufen wird, DANN ist der Antworttext gültiges JSON gemäß Schema.
  - AK2: WENN das Schema als sprachnatives Typobjekt übergeben wird (TS: zod, Python: pydantic), DANN steht das Ergebnis als geparstes Objekt zur Verfügung.
  - AK3: FALLS die Erzeugung vor Abschluss endet (Token-Limit, Abbruch), DANN ist erkennbar, dass das Ergebnis das Schema verletzen kann.
- **Abhängigkeiten:** INF-020
- **Quelle:** https://lmstudio.ai/docs/typescript/llm-prediction/structured-response

### SDK-019 — Bildeingabe
- **Priorität:** SOLL  ·  **Engine-Bezug:** neutral  ·  **Status:** Entwurf
- **Anforderung:** Das SDK MUSS Bilder als Teil einer Benutzernachricht an ein bildfähiges Modell übergeben können.
- **Akzeptanzkriterien:**
  - AK1: WENN ein Bild aus Dateipfad, Bytes oder Base64 vorbereitet und an eine Nachricht gehängt wird, DANN bezieht das Modell das Bild in die Antwort ein.
  - AK2: FALLS das Modell keine Bilder unterstützt, DANN schlägt der Aufruf mit einem verständlichen Fehler fehl.
- **Details:** Formate: JPEG, PNG, WebP.
- **Quelle:** https://lmstudio.ai/docs/typescript/llm-prediction/image-input

### SDK-020 — Spekulatives Dekodieren
- **Priorität:** KANN  ·  **Engine-Bezug:** llama.cpp, MLX  ·  **Status:** Entwurf
- **Anforderung:** WENN im Aufruf ein Draft-Modell benannt ist, MUSS das SDK die Vorhersage mit spekulativem Dekodieren ausführen lassen.
- **Akzeptanzkriterien:**
  - AK1: WENN `draftModel` gesetzt ist, DANN wird das Draft-Modell bei Bedarf automatisch geladen.
  - AK2: WENN die Vorhersage endet, DANN weisen die Statistiken die Zahl akzeptierter Draft-Tokens aus.
- **Abhängigkeiten:** LOAD-030
- **Quelle:** https://lmstudio.ai/docs/typescript/llm-prediction/speculative-decoding

## Agentenschleife und Tools

### SDK-030 — Mehrstufige Tool-Schleife
- **Priorität:** SOLL  ·  **Engine-Bezug:** neutral  ·  **Status:** Entwurf
- **Anforderung:** Das SDK MUSS eine Schleife bereitstellen, die Tool-Aufrufe des Modells ausführt, deren Ergebnisse zurückgibt und so lange fortfährt, bis das Modell ohne Tool-Aufruf antwortet.
- **Akzeptanzkriterien:**
  - AK1: GEGEBEN ein Modell und eine Liste von Tools, WENN `act(chat, tools)` aufgerufen wird und das Modell ein Tool anfordert, DANN wird dessen Implementierung ausgeführt und das Ergebnis in der nächsten Runde dem Modell übergeben.
  - AK2: WENN eine maximale Rundenzahl gesetzt ist, DANN endet die Schleife spätestens nach dieser Zahl; in der letzten Runde sind Tools nicht erlaubt.
  - AK3: WENN die Schleife endet, DANN liefert das Ergebnis die Zahl der Runden und die Gesamtdauer.
- **Quelle:** https://lmstudio.ai/docs/typescript/agent/act

### SDK-031 — Tool-Definition
- **Priorität:** SOLL  ·  **Engine-Bezug:** neutral  ·  **Status:** Entwurf
- **Anforderung:** Das SDK MUSS die Definition eines Tools aus Name, Beschreibung, typisiertem Parameterschema und Implementierung erlauben.
- **Akzeptanzkriterien:**
  - AK1: WENN ein Tool definiert und an `act` übergeben wird, DANN erhält das Modell Name, Beschreibung und Parameterschema.
  - AK2: WENN das Modell Argumente liefert, DANN werden sie vor dem Aufruf der Implementierung gegen das Schema geprüft bzw. in die deklarierten Typen umgewandelt.
  - AK3: WO Python verwendet wird, DANN genügt eine typannotierte Funktion mit Docstring als Tool-Definition.
- **Details:** Auch Definition über rohes JSON-Schema *(nur Quellcode)*.
- **Quelle:** https://lmstudio.ai/docs/typescript/agent/tools · https://lmstudio.ai/docs/python/agent/tools

### SDK-032 — Ereignisse der Agentenschleife
- **Priorität:** KANN  ·  **Engine-Bezug:** neutral  ·  **Status:** Entwurf
- **Anforderung:** Das SDK MUSS Callbacks für Rundenbeginn, Rundenende, fertige Nachrichten und Fragmente mit Rundenindex anbieten.
- **Akzeptanzkriterien:**
  - AK1: WENN eine Schleife mit drei Runden läuft, DANN wird der Callback für den Rundenbeginn dreimal mit den Indizes 0, 1, 2 aufgerufen.
  - AK2: WENN eine Nachricht (Assistent oder Tool-Ergebnis) fertig ist, DANN wird sie dem Nachrichten-Callback übergeben, sodass der Aufrufer den Verlauf fortschreiben kann.
- **Quelle:** https://lmstudio.ai/docs/python/agent/act

### SDK-033 — Fehlerbehandlung bei Tool-Aufrufen
- **Priorität:** SOLL  ·  **Engine-Bezug:** neutral  ·  **Status:** Entwurf
- **Anforderung:** FALLS ein Tool-Aufruf ungültig ist oder die Implementierung eine Ausnahme wirft, MUSS das SDK den Fehler standardmäßig als Text an das Modell zurückgeben, statt die Schleife abzubrechen.
- **Akzeptanzkriterien:**
  - AK1: FALLS die Implementierung eine Ausnahme wirft, DANN erhält das Modell deren Meldung als Tool-Ergebnis und die Schleife läuft weiter.
  - AK2: WENN ein eigener Fehler-Handler registriert ist, DANN bestimmt dessen Rückgabe, ob ein Text an das Modell geht oder die Schleife abbricht.
- **Quelle:** https://lmstudio.ai/docs/python/agent/act

### SDK-034 — Parallele Tool-Ausführung
- **Priorität:** KANN  ·  **Engine-Bezug:** neutral  ·  **Status:** Entwurf
- **Anforderung:** WO das Modell mehrere Tool-Aufrufe in einer Runde anfordert, MUSS das SDK diese auf Wunsch parallel ausführen.
- **Akzeptanzkriterien:**
  - AK1: GEGEBEN die Standardeinstellung, WENN zwei Tool-Aufrufe in einer Runde anfallen, DANN werden sie nacheinander ausgeführt.
  - AK2: WENN parallele Ausführung aktiviert ist, DANN laufen sie gleichzeitig und beide Ergebnisse gehen in die nächste Runde ein.
- **Details:** TS: `allowParallelToolExecution`; Python: `max_parallel_tool_calls` (Default 1).
- **Quelle:** https://lmstudio.ai/docs/python/agent/act

## Embeddings, Tokenisierung, Templates

### SDK-040 — Embeddings erzeugen
- **Priorität:** MUSS  ·  **Engine-Bezug:** neutral  ·  **Status:** Entwurf
- **Anforderung:** Das SDK MUSS zu einem Text oder einer Liste von Texten Embedding-Vektoren erzeugen.
- **Akzeptanzkriterien:**
  - AK1: GEGEBEN ein Embedding-Modell, WENN `embed(text)` aufgerufen wird, DANN wird ein Zahlenvektor fester Länge geliefert.
  - AK2: WENN eine Liste von Texten übergeben wird, DANN wird je Text ein Vektor in gleicher Reihenfolge geliefert.
- **Quelle:** https://lmstudio.ai/docs/typescript/embedding

### SDK-041 — Tokenisieren und Tokens zählen
- **Priorität:** SOLL  ·  **Engine-Bezug:** neutral  ·  **Status:** Entwurf
- **Anforderung:** Das SDK MUSS einen Text mit dem Tokenizer eines geladenen Modells in Token-IDs zerlegen und die Tokenzahl liefern.
- **Akzeptanzkriterien:**
  - AK1: WENN `tokenize(text)` aufgerufen wird, DANN wird die Liste der Token-IDs geliefert.
  - AK2: WENN `countTokens(text)` aufgerufen wird, DANN entspricht das Ergebnis der Länge dieser Liste.
- **Details:** Verfügbar für LLM- und Embedding-Handles.
- **Quelle:** https://lmstudio.ai/docs/typescript/tokenization

### SDK-042 — Prompt-Template anwenden
- **Priorität:** KANN  ·  **Engine-Bezug:** neutral  ·  **Status:** Entwurf
- **Anforderung:** Das SDK MUSS einen Chat-Verlauf mit dem Prompt-Template des Modells in den finalen Prompt-String umwandeln können, ohne eine Vorhersage auszulösen.
- **Akzeptanzkriterien:**
  - AK1: WENN `applyPromptTemplate(chat)` aufgerufen wird, DANN entspricht der gelieferte String exakt dem Prompt, den das Modell bei `respond(chat)` erhalten würde.
  - AK2: WENN der String tokenisiert und mit der Kontextlänge verglichen wird, DANN lässt sich vorab entscheiden, ob der Chat in den Kontext passt.
- **Quelle:** https://lmstudio.ai/docs/typescript/model-info/get-context-length

## Modellverwaltung

### SDK-050 — Modell-Handle mit Laden bei Bedarf
- **Priorität:** MUSS  ·  **Engine-Bezug:** neutral  ·  **Status:** Entwurf
- **Anforderung:** WENN ein Modell per Schlüssel angefordert wird, MUSS das SDK ein Handle auf die geladene Instanz liefern und das Modell zuvor laden, falls es nicht geladen ist.
- **Akzeptanzkriterien:**
  - AK1: GEGEBEN das Modell ist nicht geladen, WENN `model("schlüssel")` aufgerufen wird, DANN wird es geladen und ein nutzbares Handle geliefert.
  - AK2: GEGEBEN das Modell ist bereits geladen, WENN `model("schlüssel", {config, ttl})` aufgerufen wird, DANN wird die bestehende Instanz geliefert und Konfiguration und TTL werden ignoriert.
  - AK3: WENN `model()` ohne Schlüssel aufgerufen wird, DANN wird ein Handle auf ein beliebiges geladenes Modell geliefert.
- **Abhängigkeiten:** SRV-021
- **Quelle:** https://lmstudio.ai/docs/typescript/manage-models/loading

### SDK-051 — Neue Instanz erzwingen
- **Priorität:** SOLL  ·  **Engine-Bezug:** neutral  ·  **Status:** Entwurf
- **Anforderung:** Das SDK MUSS das Laden einer zusätzlichen Instanz eines Modells mit eigener Konfiguration und eigenem Bezeichner erlauben.
- **Akzeptanzkriterien:**
  - AK1: WENN eine neue Instanz mit Bezeichner geladen wird, DANN existiert sie neben bereits geladenen Instanzen desselben Modells.
  - AK2: FALLS der Bezeichner bereits vergeben ist, DANN schlägt der Aufruf mit Fehler fehl.
  - AK3: WENN kein Bezeichner angegeben wird, DANN vergibt der Server einen eindeutigen.
  - AK4: SOLANGE das Laden läuft, wird ein Fortschritts-Callback mit Werten zwischen 0 und 1 aufgerufen.
- **Quelle:** https://lmstudio.ai/docs/python/manage-models/loading

### SDK-052 — Ladekonfiguration
- **Priorität:** MUSS  ·  **Engine-Bezug:** neutral  ·  **Status:** Entwurf
- **Anforderung:** Das SDK MUSS beim Laden alle Ladeparameter des Modells setzbar machen.
- **Akzeptanzkriterien:**
  - AK1: WENN `contextLength` gesetzt ist, DANN meldet die geladene Instanz genau diese Kontextlänge.
  - AK2: WENN die Ladekonfiguration einer Instanz abgefragt wird, DANN werden die tatsächlich wirksamen Werte geliefert.
- **Details:** Dokumentierte Felder: `gpu` (Anteil, Haupt-GPU, Aufteilungsstrategie `evenly|favorMainGpu`, deaktivierte GPUs), `contextLength`, `evalBatchSize`, `flashAttention`, `keepModelInMemory`, `tryMmap`, `seed`, `ropeFrequencyBase`, `ropeFrequencyScale`, `numExperts`, `llamaKCacheQuantizationType`, `llamaVCacheQuantizationType`. Mehrheitlich llama.cpp-spezifisch.
- **Abhängigkeiten:** LOAD-002
- **Quelle:** https://lmstudio.ai/docs/typescript/api-reference/llm-load-model-config

### SDK-053 — Verweildauer (TTL) setzen
- **Priorität:** SOLL  ·  **Engine-Bezug:** neutral  ·  **Status:** Entwurf
- **Anforderung:** Das SDK MUSS beim Laden eine Leerlaufzeit angeben können, nach der das Modell automatisch entladen wird.
- **Akzeptanzkriterien:**
  - AK1: GEGEBEN ein mit `ttl=n` geladenes Modell, WENN n Sekunden ohne Anfrage vergehen, DANN ist es nicht mehr in der Liste geladener Modelle.
  - AK2: WENN innerhalb der TTL eine Anfrage eingeht, DANN beginnt die Leerlaufzeit neu.
- **Details:** Python-Default 3600 s.
- **Abhängigkeiten:** SRV-020
- **Quelle:** https://lmstudio.ai/docs/typescript/manage-models/loading

### SDK-054 — Modell entladen
- **Priorität:** MUSS  ·  **Engine-Bezug:** neutral  ·  **Status:** Entwurf
- **Anforderung:** Das SDK MUSS eine geladene Modellinstanz entladen können.
- **Akzeptanzkriterien:**
  - AK1: WENN `unload()` auf einem Handle aufgerufen wird, DANN ist die Instanz nicht mehr geladen und weitere Aufrufe auf dem Handle schlagen fehl.
- **Quelle:** https://lmstudio.ai/docs/typescript/manage-models/loading

### SDK-055 — Geladene und heruntergeladene Modelle auflisten
- **Priorität:** MUSS  ·  **Engine-Bezug:** neutral  ·  **Status:** Entwurf
- **Anforderung:** Das SDK MUSS die geladenen Instanzen und die lokal vorhandenen Modelle auflisten, jeweils filterbar nach Typ.
- **Akzeptanzkriterien:**
  - AK1: WENN die geladenen Modelle abgefragt werden, DANN entspricht das Ergebnis der Ausgabe von `ps`.
  - AK2: WENN die heruntergeladenen Modelle abgefragt werden, DANN enthält jeder Eintrag Typ, Schlüssel, Format, Anzeigename, Pfad, Größe, Parameterzahl, Architektur, maximale Kontextlänge sowie Kennzeichen für Bild- und Tool-Fähigkeit.
- **Quelle:** https://lmstudio.ai/docs/typescript/manage-models/list-downloaded

### SDK-056 — Modellinformationen
- **Priorität:** SOLL  ·  **Engine-Bezug:** neutral  ·  **Status:** Entwurf
- **Anforderung:** Das SDK MUSS zu einer geladenen Instanz deren Metadaten und die aktuelle Kontextlänge liefern.
- **Akzeptanzkriterien:**
  - AK1: WENN `getInfo()` aufgerufen wird, DANN enthält das Ergebnis die Felder aus SDK-055 sowie Instanzbezeichner und aktuelle Kontextlänge.
  - AK2: WENN `getContextLength()` aufgerufen wird, DANN wird die beim Laden wirksame Kontextlänge in Tokens geliefert.
- **Quelle:** https://lmstudio.ai/docs/typescript/model-info/get-model-info

### SDK-057 — Modelle suchen und herunterladen
- **Priorität:** KANN  ·  **Engine-Bezug:** neutral  ·  **Status:** Entwurf
- **Anforderung:** Das SDK MUSS den Online-Katalog durchsuchen und ein Modell mit Fortschrittsmeldung herunterladen können.
- **Akzeptanzkriterien:**
  - AK1: WENN nach einem Begriff gesucht wird, DANN werden Treffer geliefert, zu denen sich Downloadoptionen (Variante, Größe, Passungsschätzung zur Hardware) abrufen lassen.
  - AK2: WENN eine Option heruntergeladen wird, DANN wird ein Fortschritts-Callback aufgerufen und am Ende der Modellschlüssel geliefert.
- **Details:** In der Referenz nur in Entwurfsdokumentation und Quellcode belegt.
- **Abhängigkeiten:** DISC-001
- **Quelle:** https://github.com/lmstudio-ai/lmstudio-js/tree/main/packages/lms-client/src/repository *(nur Quellcode)*

### SDK-058 — Server- und Systemsteuerung
- **Priorität:** KANN  ·  **Engine-Bezug:** neutral  ·  **Status:** Entwurf
- **Anforderung:** Das SDK MUSS die Version des Systems abfragen sowie den HTTP-Server starten und stoppen können.
- **Akzeptanzkriterien:**
  - AK1: WENN die Version abgefragt wird, DANN wird die Version der verbundenen Instanz geliefert.
  - AK2: WENN der HTTP-Server per SDK mit Port gestartet wird, DANN nimmt dieser Port Anfragen an.
- **Quelle:** https://github.com/lmstudio-ai/lmstudio-js/tree/main/packages/lms-client/src/system *(nur Quellcode)*

### SDK-059 — Dokumente parsen und abrufen
- **Priorität:** KANN  ·  **Engine-Bezug:** neutral  ·  **Status:** Entwurf
- **Anforderung:** Das SDK MUSS Dateien für die Verwendung im Chat vorbereiten, Dokumente in Text umwandeln und eine Ähnlichkeitssuche über vorbereitete Dateien ausführen können.
- **Akzeptanzkriterien:**
  - AK1: WENN ein Dokument geparst wird, DANN wird dessen Textinhalt geliefert.
  - AK2: WENN zu einer Anfrage über vorbereitete Dateien gesucht wird, DANN werden die relevantesten Textabschnitte mit Quellenangabe geliefert.
- **Abhängigkeiten:** RAG-001
- **Quelle:** https://github.com/lmstudio-ai/lmstudio-js/tree/main/packages/lms-client/src/files *(nur Quellcode)*
