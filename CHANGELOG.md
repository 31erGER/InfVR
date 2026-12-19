# Änderungsprotokoll (Changelog)

Alle wesentlichen Änderungen an InfVR werden in dieser Datei dokumentiert. Das Format orientiert sich an [Keep a Changelog](https://keepachangelog.com/de/1.1.0/), die Versionsnummern folgen [Semantic Versioning](https://semver.org/).

Neue Version setzen: `bash tools/version.sh patch|minor|major|<X.Y.Z>` (hält `Cargo.toml`, `Cargo.lock`, `crates/app-tauri/tauri.conf.json`, `frontend/package.json` und `frontend/package-lock.json` synchron).

## [0.2.0] — 2026-12-19

### Neu
- **Versionsführung und Anzeige in der Oberfläche:** einheitliche Versionsprüfung und -erhöhung per `tools/version.sh`, Bau-Revision (Git-Kurz-Commit) in `system.info`, Versionsanzeige in Navigationsleiste/Kopfzeile und kopierbare Versionsangabe unter *Einstellungen → Darstellung*.
- **Template-Vergleich:** direkter Nebeneinander-Vergleich zweier beliebiger Templates (einschließlich ungespeicherter Entwürfe) mit Abgleich wiederholbarer Einzel-Abschnitte (`models[…]`), Filter „nur Unterschiede“, Suche und Seitenwechsel.
- **Modellfilter nach installierter Engine:** direkter Schalter „nur mit installierter Engine“ in *Modelle* (Katalog und Marketplace).
- **Kontext- und Ausgabelänge am Modell-Endpunkt:** `GET /v1/models` veröffentlicht `max_model_len`, `context_length`, `context_window`, `contextWindow` sowie `max_output_tokens`, `max_completion_tokens`, `max_tokens`, `maxTokens`; *Client verbinden* gibt `contextWindow` und `maxTokens` für Pi und Paperclip mit aus.
- **Radiance-Parameter-Overlay:** strukturierte Zuordnung der Radiance-Schlüssel nach Kategorien (`radiance-overlay.toml`) und vollständige Suche/Filterung in wiederholbaren `models[…]`-Abschnitten.

### Geändert
- **Qwen3.8-27B-IQ5R-Vorlagen:** zwei Fassungen ohne Qualitätsverlust (verlustfreier `bf16`-KV-Cache, `f32`-DeltaNet-Zustand, `xhigh`-Denken, `temp=1.0`, `top-p=0.95`, `top-k=20`, `reasoning-effort-map: high=xhigh`): *mehrere Agenten* (`80k`, 4 parallel) und *eine Sitzung* (`160k`, 1 Stream).
- **Systemprüfung und Container-Installation:** nicht installierte Engines und ungenutzte Varianten als eingeklappte Hinweise, Erkennung von Docker Desktop samt Schutz vor Container-Installationen in eine VM ohne GPU, direkte Abhilfe-Befehle.
- **Start- und Absturz-UX:** aussagekräftige Fehlerzeile bei Radiance-Abstürzen, direkter Weg „Template bearbeiten“ auf der Absturzkarte, „Speichern & starten“ bei geänderten Standard-Templates, kompakte Parameter-Kennwerte auf der Startseite.

## [0.1.0] — 2026-12-18

### Neu
- Erster vollständiger Stand von InfVR (Phasen 1 bis 13): Hintergrunddienst (`infvr-daemon`, `infvr-server`, `infvr-ctl`), Desktop-Hülle (Tauri), neue und bisherige Weboberfläche, Modell-Endpunkt mit automatischem Modellwechsel, Leitplanken, Stillstands- und GPU-Freigabewächter, Modellkatalog, Marketplace, Standard-Templates sowie Adapter für Radiance, vLLM, llama.cpp und Paiton.
