# E-045 — Marketplace-Aktualisierung, Hugging-Face-Entdeckung und Muse Glimmer 1.5 30B

- **Datum:** 21.12.2026
- **Status:** angenommen
- **Entschieden von:** Auftraggeber (Rückfragen vom 21.12.2026); Einzelheiten von Antigravity
- **Betrifft:** DL-001/AK6, DL-011, DL-012, CMD-009; `crates/adapters/assets/empfehlungen.toml`, `crates/adapters/assets/vorlagen/radiance-muse-glimmer-15-*.toml`, `crates/core/src/recommend.rs`, `crates/core/src/template.rs`, `crates/core/src/app_settings.rs`, `crates/daemon/src/app/downloads.rs`, `frontend/src/views/Recommendations.svelte`, `frontend/src/ui/SettingsView.svelte`

## Anlass

Für Metas dichtes 30B-Coding- und Vision-Modell **Muse Glimmer 1.5 30B** (Apache 2.0, veröffentlicht am 18.12.2026) existieren bereits getestete Radiance-Fassungen mit integriertem DFlash2-Drafter (`Danielkgr/Muse-Glimmer-1.5-30B-IQ4R-Radiance` mit eingebettetem Radiance-Chat-Template sowie `Tangenius/Muse-Glimmer-1.5-30B-U5-DFlash2-Radiance` als 5-Bit-Fassung mit beigelegtem `muse15.jinja`). Bisher blieb der Marketplace auf den Stand beim Bauen von `infvr-server` eingefroren, sodass neue Modelle erst nach einem vollständigen Neubau erschienen.

## Entscheidung

1. **Muse Glimmer 1.5 30B im Marketplace und als Standard-Templates:**
   - Aufnahme beider geprüfter Radiance-Fassungen (`radiance-muse-glimmer-15-iq4r` und `radiance-muse-glimmer-15-u5`) in `empfehlungen.toml` (Stand 4) inklusive Begleitdatei `extra_files = ["muse15.jinja"]` für die U5-Fassung.
   - Zwei abgestimmte Radiance-Vorlagen (`radiance-muse-glimmer-15-iq4r.toml` und `radiance-muse-glimmer-15-u5.toml`, je Mehr-Agenten- und Einzelsitzungs-Fassung, 262k Kontext, DFlash2, `i8`-KV-Cache); die U5-Vorlage bindet `{model_dir}/muse15.jinja` über `override-chat-template` ein.
2. **Gepflegte Fern-Aktualisierung des Marketplace (`DL-011`):**
   - Einstellbare Quelle `recommendations_url` (Vorgabe: `empfehlungen.toml` auf `main` des Projekts; leer schaltet ab).
   - Abruf über `recommendations.sync` (auf Klick) sowie opt-in höchstens einmal in 24 Stunden beim Öffnen der Oberfläche über `recommendations.sync_auto`, gebunden an dieselbe Zustimmung wie Engine-Updates (`update_search = "allowed"`, ENG-019).
   - Ablage getrennt als `empfehlungen-remote.toml`; eine eigene `empfehlungen.toml` wird nie stillschweigend überschrieben, fehlende neue kuratierte Einträge lassen sich aber mit einem Klick zusammenführen (`recommendations.merge_curated`).
3. **Live-Entdeckung neuer Radiance-Modelle auf Hugging Face (`DL-012`):**
   - Auf ausdrückliche Aktion (`recommendations.discover`) Abruf der Hugging-Face-API nach Radiance-Modellen (`.rad` inkl. `.jinja`-Begleitdateien).
   - Ein-Klick-Übernahme (`recommendations.import_hf`) liest die exakte Dateigröße über den Dateibaum des Repositories, prüft den Eintrag gegen `RecommendationList::from_toml` und ergänzt ihn in der eigenen `empfehlungen.toml`, sodass weiterhin ausschließlich Einträge der gepflegten Liste über den bestätigten Download-Weg (DL-003 bis DL-007) geladen werden.

## Begründung

Die Kombination aus gepflegtem Fern-Katalog und ausdrücklicher Hugging-Face-Entdeckung verbindet verlässliche, getestete Standard-Einträge (samt VRAM-Angaben und fertigen Templates) mit sofortigem Zugriff auf tagesaktuelle Community-Konvertierungen — ohne die Datenschutz- und Sicherheitsgrundsätze (`DL-008`, `ENG-019`, keine stillen Netzabfragen, keine unbestätigten Downloads) aufzuweichen.

## Verworfene Alternativen

- **Weiterhin eingefrorener Marketplace im Paket:** Neue Modelle erschienen erst nach einem vollständigen Neubau des Produkts; das war der Auslöser für diese Entscheidung.
- **Stille Selbstaktualisierung der gepflegten Liste:** Würde den Grundsatz „aktualisiert wird nur auf ausdrückliche Aktion“ verletzen; deshalb nur Abruf auf Klick oder nach einmaliger, auf 24 Stunden begrenzter Zustimmung.
- **Direkter Download von Hugging Face ohne Zwischenschritt über die gepflegte Liste:** Umgehe die Prüfungen des bestätigten Download-Wegs (DL-003 bis DL-007); deshalb nimmt die Übernahme den Eintrag erst in die eigene Liste auf.

## Folgen

- `DL-011` und `DL-012` werden in `req/18` aufgenommen (Phase 13) und mit Offline-Tests in `infvr-core`, `infvr-daemon` und der Oberfläche abgedeckt.
- `AppSettings` erhält `recommendations_url`; die Oberfläche bindet das Feld unter „Einstellungen → Updates“ sowie in der bisherigen Oberfläche ein.
