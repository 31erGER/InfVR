# E-048 — Flag-Gruppen nach Gebrauchsfall und Wirkung

- **Datum:** 23.12.2026
- **Status:** vorgeschlagen
- **Entschieden von:** Claude (Vorschlag)
- **Betrifft:** req/18 (FLAG-012), `crates/core/src/overlay.rs`, `crates/adapters/assets/{llamacpp,vllm,radiance}-overlay.toml`, `frontend/src/lib/params.ts`, `frontend/src/ui/Params.svelte`, `frontend/src/views/Editor.svelte`

## Anlass

Im Template-Editor waren die Flags seit FLAG-012 in Gruppen geordnet, aber die Gruppen folgten dem inneren Aufbau der Engines (`Wesentliches`, `Speicher und KV-Cache`, `GPU und Auslagerung`, `Leistung und Batching`, …). Der Auftraggeber fand die Gruppen nicht hilfreich und verlangte am 23.12.2026 Gruppen nach dem Gebrauchsfall und der Wirkung: Man soll eine Gruppe finden, weil man etwas erreichen will, nicht weil ein Unter­system der Engine ein Flag besitzt.

## Entscheidung

- **Gemeinsames Vokabular für alle drei Engines** (Reihenfolge = Anzeige­reihenfolge), jede Gruppe mit einem `hint` in einem Satz zur Wirkung:
  1. `start` — „Starten & Erreichen" — „Womit der Server läuft und wo Clients ihn finden."
  2. `context` — „Kontext & Gedächtnis" — „Wie viel Text das Modell gleichzeitig im Blick behält und was wiederverwendet wird."
  3. `fits` — „Passt es auf die GPU?" — „Ob Modell und Cache in den Videospeicher passen – sonst auslagern oder kleiner rechnen."
  4. `speed` — „Schnelligkeit & Parallelität" — „Wie schnell Antworten kommen und wie viele Anfragen gleichzeitig bedient werden."
  5. `answers` — „Antwortstil & Kreativität" — „Wie sicher, zufällig oder ausführlich das Modell antwortet."
  6. `chat` — „Chat, Werkzeuge & Format" — „Wie Antworten an Clients, Werkzeuge und Denkspuren übergeben werden."
  7. `draft` — „Schneller mit kleinem Entwurfsmodell" — „Ein kleines Modell schlägt Text vor, das große prüft ihn."
  8. `media` — „Bilder & Ton" — „Wie Bilder und Ton an das Modell gelangen und wie viel sie kosten." (llama.cpp und vLLM; Radiance hat keine)
  9. `observe` — „Beobachten & Fehler finden" — „Was der Server meldet, damit man Engpässe und Fehler sieht."
- **Zuordnung nach Wirkung, nicht nach Herkunft:** Ein Flag gehört in die Gruppe, deren Effekt es am stärksten verändert. Grenzfälle: `--fit*`, `--n-gpu-layers`, `--cpu-moe`, `--gpu-memory-utilization`, `--dtype`, `--quantization` → `fits`; `--flash-attn`, `--parallel`, Batching, Threads, `scheduler.*`, `max-num-seqs` → `speed`; KV-Cache-Datentypen, Prefix-Cache, `--max-model-len` → `context`; Sampling und `--reasoning-effort`/`--reasoning-budget` → `answers`; Chat-Vorlagen, Tool-/Reasoning-Parser, `--reasoning-format` → `chat`; Metriken, `--slots`, `--props` und Protokollierung → `observe`; `--webui` → `start`.
- **`hint` ist optional:** `CategoryDef.hint` hat einen leeren Standardwert; eine Zuordnungsdatei ohne `hint` (z. B. eine Kopie unter `~/.config/infvr/overlays/`) bleibt gültig und zeigt keinen Hinweis. Der Hinweis steht unter dem Gruppen­namen in beiden Editoren (neue Oberfläche und `Editor.svelte`).
- **Unverändert:** `basic`-Einstufung jedes Flags (FLAG-013), Prioritäten innerhalb der neuen Gruppen (neu nummeriert, Reihenfolge wie bisher), `uncategorized`, alle FLAG-012/AK1–AK5-Garantien. Kein Flag wurde entfernt, umbenannt oder verborgen (geprüft: gleiche Schlüssel­mengen und `basic`-Mengen je Datei gegenüber dem Stand vor der Änderung).

## Begründung

- Die Gruppe beantwortet dann die Frage „Was will ich verändern?", statt „Wo in der Engine sitzt das?". Der `hint` macht die Wirkung ohne Öffnen der Gruppe erkennbar.
- Ein gemeinsames Vokabular über die Engines hinweg spart Umgewöhnung beim Wechsel zwischen llama.cpp, vLLM und Radiance; engine­eigene Gruppen (`media` nur bei llama.cpp/vLLM, `draft` nur bei llama.cpp/Radiance) fallen einfach weg, wenn sie leer sind.
- Der `hint` als optionales Feld hält die Zuordnungsdatei als reine Daten­datei änderbar (FLAG-012/AK5) und schützt bestehende Kopien des Benutzers.

## Verworfene Alternativen

- **Nur Umbenennung ohne Neuzuordnung:** Die Titel wären freundlicher, aber Flags wie `--fit` stünden weiterhin unter „Speicher". Verworfen: Die Wirkung, nicht nur der Name, war der Mangel.
- **Gruppen je Engine frei wählen:** Würde die gemeinsame Orientierung verlieren. Verworfen zugunsten des gemeinsamen Vokabulars mit leeren Gruppen.
- **`hint` als Pflichtfeld:** Würde vorhandene Zuordnungsdateien des Benutzers ungültig machen. Verworfen zugunsten des leeren Standards.

## Folgen

- FLAG-012-Details in `req/18` nennen die neuen Kategorien und den `hint`.
- `Group` trägt jetzt `hint` (generierter TS-Typ neu erzeugt); `params.ts` reicht ihn durch `VisibleGroup` und `FilteredInstanceGroup` weiter.
- Die drei mitgelieferten Zuordnungsdateien sind neu sortiert; jede Zeile ist nur eine Kategorie- bzw. Prioritätsänderung.

## Offen

- Bestätigung des Auftraggebers, ob die Grenzfall­zuordnungen (insbesondere `--flash-attn` → `speed` und `reasoning-effort` → `answers`) so stehen bleiben sollen.