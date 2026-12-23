# E-057 — GPU-Speicher-Aufteilung bei Radiance: gemeldete KV-Cache-Belegung statt Preset-Grenze

- **Datum:** 23.12.2026
- **Status:** angenommen
- **Entschieden von:** Auftraggeber (Korrektur des Ansatzes am 23.12.2026; in Release 0.9.0 freigegeben)
- **Betrifft:** `crates/core/src/context.rs`, `crates/core/src/kv_cache.rs`, `crates/adapters/src/engines/radiance.rs`, `crates/daemon/src/app/context.rs`, `crates/daemon/src/app/kv_cache.rs`, `frontend/src/ui/memory.ts`, `frontend/src/ui/Ring.svelte`, `frontend/src/ui/metrics.svelte.ts`, `req/18-zielprodukt-engine-launcher.md` (UI-013/AK7)
- **Ersetzt:** E-054 (Preset-Grenze als Benennungsgrundlage)

## Anlass

E-054 benannte den Rest des GPU-Speicher-Rings bei Radiance über die Preset-Grenze `max-model-len`. Der Auftraggeber wies das am 23.12.2026 zurück: Auf Messen aus dem Preset war bereits bei UI-008/AK6 entschieden worden, dass Preset-Angaben nie als gemessene Werte erscheinen dürfen.

## Erhebung am Image

Am 23.12.2026 wurde Radiance 2.10.0 (`stilldeadcode/radiance:latest`) lokal mit Host-Backend und residentem Modell (SmolLM2-135M, `max-model-len: 4096`) gestartet und die Endpunkte live abgefragt:

- `GET /metrics` antwortet auch vom Rechner aus (keine Loopback-Beschränkung) und meldet `radiance:kv_cache_max_bytes` (189 480 960 B, eine Karte) und `radiance:kv_cache_max_tokens` (8224) – übereinstimmend mit der Startmeldung `vram_kv 181.00 MiB`. Die Kennzahl ist die Höchstbelegung des Caches („with every block it lends the experts taken back“), nicht der laufende Beleg.
- `GET /v1/models` meldet je Eintrag das von der Engine verwendete `max_model_len` sowie `vram_bytes_per_card`. `GET /slots` liefert 404.
- `GET /admin/fleet` verweigert Anfragen vom Rechner (403, „local operator only“); die Admin-Routen sind loopback-only und für den Dienst unbrauchbar.

## Entscheidung

- **KV-Cache aus der Engine:** Neuer Adapter-Haken `kv_cache_metric()` (Radiance: `/metrics`, `radiance:kv_cache_max_bytes` / `radiance:kv_cache_max_tokens`) und neuer Dienstbefehl `server.kv_cache` (`infvr_core::kv_cache::KvCache`). Der Ring zerlegt den Rest, wenn die gemeldete Höchstbelegung in den Rest passt, in „KV-Cache“ und „Puffer & Treiber“; passt sie nicht, gilt die bisherige Benennung. Die Ansicht nennt die Tokenzahl als Höchstbelegung, nicht als Beleg.
- **Kontext aus `/v1/models`:** Neuer Adapter-Haken `context_models_path()` (Radiance: `/v1/models`); `fetch_context` fragt den Slot-Endpunkt vor und fällt sonst auf den Modell-Endpunkt zurück (`parse_models_context`, `max_model_len` je Eintrag). Die Preset-Grenze wird nirgends mehr als Grundlage verwendet.
- **E-054 zurückgenommen:** `configuredContextBound`, `contextBoundTokens`, `boundTokens` und die Preset-Hinweiskarte sind entfernt; die Instanz-Pfad-Erkennung (`models[<id>].model`) bleibt, weil sie nur Dateigrößen auflöst.

## Begründung

- Beide Werte stammen jetzt aus der laufenden Engine und sind am Image erhoben, statt aus dem Preset oder aus Binär-Strings abgeleitet.
- Die Höchstbelegung ist eine echte Zuteilung des Caches; als solche benannt, täuscht sie keine laufende Auslastung vor.

## Verworfene Alternativen

- **`/admin/fleet` auslesen:** Verworfen – loopback-only, vom Dienst (Rechner) mit 403 abgewiesen.
- **Preset-Grenze (E-054):** Verworfen vom Auftraggeber; widerspricht UI-008/AK6.
- **KV-Bytes aus `max-model-len` × `max-num-seqs` schätzen:** Verworfen – Bytes je Token stehen weder in Einstellungen noch im Frontend; die gemeldete Kennzahl ersetzt jede Schätzung.

## Folgen

- UI-013/AK7 in `req/18-zielprodukt-engine-launcher.md` entsprechend geändert; Index neu gebaut.
- Tests: `crates/core/tests/context.rs` und `crates/core/tests/kv_cache.rs` (Parser), `crates/adapters/tests/kennzahlen.rs` (Haken), `frontend/src/ui/memory.test.ts` und `frontend/src/ui/Shell.test.ts` (Aufteilung, gemeldete Belegung).
- Kein Preset-Format- oder Overlay-Änderung; `live_context` und der Gateway-Verlauf unverändert.

## Offen

- Abnahme mit echter GPU am Zielrechner: ob die `/metrics`-Werte unter Last die Ring-Anteile realistisch abbilden (Höchstbelegung vs. laufender Beleg).