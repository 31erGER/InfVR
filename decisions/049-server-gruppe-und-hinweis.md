# E-049 — Eigene Server-Gruppe und Hinweis auf abweichende Server-Einstellungen

- **Datum:** 23.12.2026
- **Status:** vorgeschlagen
- **Entschieden von:** Claude (Vorschlag)
- **Betrifft:** req/18 (FLAG-012), `crates/adapters/assets/{llamacpp,vllm,radiance}-overlay.toml`, `frontend/src/lib/params.ts`, `frontend/src/ui/Params.svelte`, `frontend/src/views/Editor.svelte`

## Anlass

Die Gruppen nach dem Gebrauchsfall (E-048) erschienen doppelt: einmal für die globalen Einstellungen und einmal je Modell-Exemplar, weil dieselben Kategorien auf beide Ebenen angewandt wurden. Außerdem war nicht erkennbar, dass Server-Einstellungen (Port, Schlüssel, gemeinsame Budgets) für den ganzen Prozess gelten und beim Laden eines anderen Templates mit abweichenden Server-Einstellungen der laufende Server seine Einstellungen behält.

## Entscheidung

- **Eigene Gruppe `server`** („Server"), erste Gruppe jeder Zuordnungsdatei, mit Hinweis: „Gilt für den ganzen Prozess, nicht für ein einzelnes Modell: Erreichbarkeit, gemeinsame Budgets und Planung. Wirkt erst nach einem Neustart."
  - Radiance: alle nicht-wiederholbaren Abschnitte (`server.*`, `memory.*`, `scheduler.*`, `cards`) — die oberste Ebene zeigt dann nur noch die Server-Gruppe, die Modell-Exemplare nur noch die Gebrauchsfall-Gruppen. Die Doppelführung entfällt.
  - llama.cpp und vLLM: nur Erreichbarkeit und Schlüssel (`--host`, `--port`, `--api-key`, `--api-key-file` bzw. `--shutdown-timeout`); Modellwahl (`--model`, `--alias`, `--served-model-name`, …) bleibt in `start`.
- **Hinweis bei abweichenden Server-Einstellungen:** Weicht der geöffnete Entwurf in einem Schlüssel der Server-Gruppe vom laufenden Server ab (`differingServerSettings` in `frontend/src/lib/params.ts`), zeigt der Editor einen Hinweis mit den abweichenden Schlüsseln: Der laufende Server behält seine Einstellungen, bis er neu gestartet wird; beim Start des Templates wird der alte Server beendet und die neuen Server-Einstellungen gelten. Die Meldung erscheint in der neuen Oberfläche (`Params.svelte`) und im bisherigen Editor (`Editor.svelte`).
- **Unverändert:** `basic`-Einstufungen, alle FLAG-012/AK1–AK5-Garantien, die Gebrauchsfall-Gruppen aus E-048.

## Begründung

- Prozess-Einstellungen sind keine Modellauswahl: Ein zweiter Port oder ein zweites Budget pro Modell wäre physikalisch falsch; die Trennung nach Umfang (Prozess vs. Modell) ist die einzige, die in allen drei Engines stimmt.
- Der Hinweis beantwortet die Frage, die beim Wechsel zwischen Templates sonst erst am laufenden Server auffällt: Server-Einstellungen wechseln nie „mit", sondern nur durch einen Neustart, bei dem der alte Server beendet wird.

## Verworfene Alternativen

- **Gleiche Gruppen auf beiden Ebenen belassen und nur anders stilen:** Die Doppelführung bliebe bestehen; verworfen zugunsten der echten Trennung nach Umfang.
- **Server-Einstellungen in den jeweiligen Gebrauchsfall-Gruppen lassen:** Genau der Zustand vor dieser Entscheidung; verworfen, weil `server.port` dann unter „Starten & Erreichen" steht, während das Modell dieselbe Gruppe noch einmal zeigt.

## Folgen

- Die drei Zuordnungsdateien haben die `server`-Gruppe; Fixture-Tests prüfen, dass sie keine Modell-Schlüssel enthält (Radiance) bzw. mit `--host` beginnt (vLLM).
- `params.ts` trägt `SERVER_GROUP_ID`, `serverSettingKeys` und `differingServerSettings` mit Tests.

## Offen

- Bestätigung des Auftraggebers, ob `--shutdown-timeout` (vLLM) und `--webui` (llama.cpp, bleibt in `start`) in der Server-Gruppe stehen sollen.