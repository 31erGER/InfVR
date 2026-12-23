# E-054 — GPU-Speicher-Aufteilung bei Radiance: Preset-Grenze statt „Sonstiges belegt“

- **Datum:** 23.12.2026
- **Status:** ersetzt durch E-057
- **Entschieden von:** Auftraggeber (Default am 23.12.2026 mit „go“ bestätigt; in Release 0.8.0, `0a01e73`, freigegeben)
- **Betrifft:** `frontend/src/ui/memory.ts`, `frontend/src/ui/Ring.svelte`, `frontend/src/ui/memory.test.ts`, `frontend/src/ui/Shell.test.ts`, `req/18-zielprodukt-engine-launcher.md` (UI-013/AK7)

## Anlass

Auf der Startseite zerlegte der GPU-Speicher-Ring das Belegte bei llama.cpp in Modell, Drafter, Vision und „Kontext & Puffer“, bei Radiance nur in „Modell“ und „Sonstiges belegt“. Der Auftraggeber fragte am 23.12.2026, warum und ob die Radiance-Variante besser werden kann.

## Befund

- Der Rest heißt „Kontext & Puffer“ nur, wenn die Engine eine effektive Kontextlänge meldet (`metrics.context.available`). Das kann nur llama.cpp (`context_path()` → `/slots` mit `n_ctx` je Slot); Radiance und vLLM melden nichts (Standard `None` in `crates/adapters/src/engines/mod.rs`).
- Die Modell- bzw. Drafter-/Vision-Anteile kommen aus Dateigrößen und CLI-Schlüsseln (`--model`, `--model-draft`, `--mmproj`). Radiance nutzt YAML-Instanzpfade (`models[<id>].model`); Drafter und Vision-Turm liegen im `.rad`-Container, nicht in eigenen Dateien.
- Geprüft an der mitgelieferten Hilfe-Fixture (Radiance 2.7.0) und am lokal vorhandenen Image `stilldeadcode/radiance:latest` (2.10.0, `--help` und Binär-Strings): Es existiert kein dokumentierter Endpunkt für effektive Kontextlänge oder VRAM-Aufteilung. `/admin/fleet` und `/metrics` (darunter `radiance:kv_cache_max_bytes`) tauchen im Binärbild auf, ihre Antwortformen sind aber nur aus der eingebetteten Dashboard-JS ableitbar — ungeprüft und an der hier nicht möglichen GPU-Passthrough-Prüfung nicht erhoben. Nach den Projektregeln werden sie nicht verwendet.

## Entscheidung

- **Preset-Grenze als Benennungsgrundlage:** Fehlt eine gemessene Kontextlänge, darf der Rest „Kontext & Puffer“ heißen, wenn das Preset eine Kontextgrenze trägt (`max-model-len`, bei Radiance `models[<id>].max-model-len`). Die Bytes bleiben gemessen (Rest nach Abzug der Modelldateien); nur die Grundlage der Benennung ist das Preset. Der Anteil trägt sie als `boundTokens`, die Ansicht schreibt „Kontext aus Preset: bis zu N Token (nicht gemessen)“. Eine gemessene Länge geht der Grenze immer vor.
- **Instanzpfade erkennen:** Der Modellanteil summiert `model_ref`, `--model`/`-m` und alle `models[<id>].model`-Werte (entdupliziert, geteilte Dateien über alle Teile).
- **Grenze eindeutig wählen:** Vorrang hat die Instanz, deren Modelldatei geladen ist; sonst eine einzige Instanzgrenze, sonst eine einzige allgemeine Grenze (`defaults.` oder oberste Ebene). `max-model-len: 0` heißt bei Radiance den Trainingskontext und liefert keine Grenze; mehrdeutige Angaben liefern keine.
- **Kein Backend-Wissen:** `server.context`, `EffectiveContext` und der Gateway (`live_context`) bleiben unverändert — Preset-Werte werden dort nie als gemessene Länge ausgegeben.

## Begründung

- Die Aufteilung bleibt ehrlich: Gemessen wird weiter nur das Belegte und die Dateigrößen; die Preset-Grenze ersetzt keine Messung, sondern benennt nur den Rest, der auch bei Radiance KV-Cache, Puffer und Treiber enthält.
- Die Änderung ist rein frontendseitig und gegen simulierte Daten testbar; ein echter Endpunkt-Aufbau würde unprüfbare Annahmen über Radiances Status-API einschleppen.

## Verworfene Alternativen

- **`/admin/fleet` oder `/metrics` auslesen:** Verworfen — Antwortformen ungeprüft (nur Binär-Strings bzw. eingebettete Dashboard-JS, Stand 2.10.0, während der Adapter an 2.7.0 gepinnt ist), kein GPU-Passthrough zur Live-Prüfung. Sobald am Zielrechner erhoben, kann ein echter Endpunkt nachgezogen werden.
- **KV-Cache-Bytes aus `max-model-len` × `max-num-seqs` schätzen:** Verworfen — Bytes je Token (Layer, KV-Heads, Head-Dimension, Dtype) stehen weder in den Einstellungen noch im Frontend; eine Schätzung wäre erfunden.
- **„Sonstiges belegt“ beibehalten:** Verworfen — der Auftraggeber wollte eine bessere Radiance-Variante; die Preset-Grenze ist die einzige verifizierbare Zusatzinformation.

## Folgen

- UI-013/AK7 in `req/18-zielprodukt-engine-launcher.md` entsprechend geändert; Index neu gebaut.
- Neue Tests `UI-013/AK7` in `frontend/src/ui/memory.test.ts` (Instanzmodell, Preset-Grenze, gemessen geht vor, `0`, Mehrdeutigkeit, `defaults`) und ein Radiance-Integrationsfall in `frontend/src/ui/Shell.test.ts`.
- Keine Änderung an Rust-Code, Adapter-Schnittstelle oder Preset-Format.

## Offen

- Echte Radiance-Status-API am Zielrechner erheben (Endpunkt, Antwortform, ob sie effektive Kontextlänge oder VRAM-Anteile je Modell meldet) — dann kann die Preset-Grenze durch eine Messung ersetzt werden.